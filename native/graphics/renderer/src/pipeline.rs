use crate::{Renderer2D, Vertex2D};
use wgpu::{Buffer, BufferUsages, Device, Queue};

const SHADER: &str = include_str!("primitives.wgsl");

fn viewport(width: u32, height: u32) -> [f32; 4] {
    [2. / width as f32, -2. / height as f32, -1., 1.]
}

fn buffer(device: &Device, label: &str, size: u64, usage: BufferUsages) -> Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub(crate) struct Pipeline {
    pub textures: crate::texture::TextureManager,
    runs: Vec<(wgpu::BindGroup, std::ops::Range<u32>)>,
    pipeline: wgpu::RenderPipeline,
    viewport: Buffer,
    group: wgpu::BindGroup,
    vertices: Buffer,
    indices: Buffer,
}

impl Pipeline {
    pub fn new(device: &Device, queue: &Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("primitives.wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(80),
                },
                count: None,
            }],
        });
        let viewport = buffer(device, "viewport", 80, BufferUsages::UNIFORM);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport"),
            layout: &group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: viewport.as_entire_binding(),
            }],
        });
        let textures = crate::texture::TextureManager::new(device, queue);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("2D"),
            bind_group_layouts: &[Some(&group_layout), Some(&textures.layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("2D"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex2D>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x4,2=>Uint32,3=>Float32x2],
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            textures,
            runs: vec![],
            pipeline,
            viewport,
            group,
            vertices: buffer(device, "vertices", 4096, BufferUsages::VERTEX),
            indices: buffer(device, "indices", 1024, BufferUsages::INDEX),
        }
    }

    pub fn resize(&self, queue: &Queue, width: u32, height: u32) {
        queue.write_buffer(
            &self.viewport,
            0,
            bytemuck::bytes_of(&viewport(width, height)),
        );
    }

    pub fn upload(
        &mut self,
        device: &Device,
        queue: &Queue,
        scene: &Renderer2D,
    ) -> Result<u32, &'static str> {
        self.runs.clear();
        for run in &scene.commands.runs {
            let (h, s) = run
                .key
                .unwrap_or((self.textures.white(), Default::default()));
            let group = self.textures.bind(h, s).ok_or("Stale texture handle")?;
            self.runs.push((group.clone(), run.indices.clone()))
        }
        if let Some(camera) = scene.camera {
            queue.write_buffer(
                &self.viewport,
                16,
                bytemuck::bytes_of(&camera.view_projection_matrix().to_cols_array()),
            );
        } else if scene.vertices.iter().any(|v| v.world != 0) {
            return Err("Мировая геометрия требует камеру");
        }
        let count =
            u32::try_from(scene.indices.len()).map_err(|_| "Слишком много индексов в кадре")?;
        if count == 0 {
            return Ok(0);
        }
        let limit = device.limits().max_buffer_size;
        for (target, usage, label, data) in [
            (
                &mut self.vertices,
                BufferUsages::VERTEX,
                "vertices",
                bytemuck::cast_slice::<_, u8>(&scene.vertices),
            ),
            (
                &mut self.indices,
                BufferUsages::INDEX,
                "indices",
                bytemuck::cast_slice(&scene.indices),
            ),
        ] {
            let required = data.len() as u64;
            if required > limit {
                return Err("Размер буфера кадра превышает возможности GPU");
            }
            if required > target.size() {
                *target = buffer(
                    device,
                    label,
                    required.next_power_of_two().min(limit),
                    usage,
                );
            }
            queue.write_buffer(target, 0, data);
        }
        Ok(count)
    }

    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        background: crate::Color,
        count: u32,
    ) {
        let [r, g, b, a] = background.linear().map(f64::from);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        if count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (group, range) in &self.runs {
            pass.set_bind_group(1, group, &[]);
            pass.draw_indexed(range.clone(), 0, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screen_to_ndc() {
        for (width, height) in [(1280, 720), (600, 900), (1, 1)] {
            let [sx, sy, tx, ty] = viewport(width, height);
            let project = |x: f32, y: f32| [x * sx + tx, y * sy + ty];
            let (w, h) = (width as f32, height as f32);
            assert_eq!(project(0., 0.), [-1., 1.]);
            assert_eq!(project(w / 2., h / 2.), [0., 0.]);
            assert_eq!(project(w, h), [1., -1.]);
        }
    }

    #[test]
    fn validate_shader() {
        let module = naga::front::wgsl::parse_str(SHADER).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
    }
}
