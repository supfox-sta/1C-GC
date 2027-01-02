//! Shared graphics context and explicit render targets. No dependency on window events or the compiler.
#[cfg(all(test, feature = "gpu-tests"))]
mod gpu_tests;
mod pipeline;
mod space;
pub mod sprite;
pub mod texture;
pub use space::{Aabb, Camera2D, Hierarchy, Pose, inverse};
mod scene;

use pipeline::Pipeline;
pub use scene::{Color, Rect, Renderer2D, Transform2D, Vertex2D};
use std::sync::{Arc, OnceLock};
use wgpu::CurrentSurfaceTexture as Frame;

/// Owns the surface and its device for one window.
pub struct Renderer {
    immediate: bool,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: GraphicsContext,
}

/// Reusable render destination, allocated once per size.
pub struct TextureTarget {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}
impl TextureTarget {
    /// Underlying format and physical extent are available from the texture.
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }
}

/// A window-independent device, queue and reusable pipeline for one sRGB format.
pub struct GraphicsContext {
    device: wgpu::Device,
    queue: wgpu::Queue,
    backend: String,
    format: wgpu::TextureFormat,
    pipeline: Pipeline,
    failure: Arc<OnceLock<&'static str>>,
}

/// Action for the window after an attempted presentation.
#[derive(PartialEq, Debug)]
pub enum Outcome {
    Presented,
    Retry,
    Idle,
    Lost,
}

fn drawable(width: u32, height: u32) -> bool {
    width != 0 && height != 0
}

impl GraphicsContext {
    pub fn textures(&mut self) -> &mut texture::TextureManager {
        &mut self.pipeline.textures
    }
    /// Create a context for offscreen-only use without any surface.
    pub async fn headless() -> Result<Self, Box<dyn std::error::Error>> {
        let adapter = wgpu::Instance::default()
            .request_adapter(&Default::default())
            .await?;
        Self::create(&adapter, wgpu::TextureFormat::Rgba8UnormSrgb).await
    }
    async fn create(
        adapter: &wgpu::Adapter,
        format: wgpu::TextureFormat,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let info = adapter.get_info();
        tracing::info!(name=%info.name,backend=?info.backend,device=?info.device_type,"GPU");
        let (device, queue) = adapter.request_device(&Default::default()).await?;
        let failure = Arc::new(OnceLock::new());
        let errors = failure.clone();
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            tracing::error!(%error, "GPU");
            errors.get_or_init(|| match error {
                wgpu::Error::OutOfMemory { .. } => "Недостаточно видеопамяти",
                wgpu::Error::Validation { .. } => "Ошибка валидации GPU",
                wgpu::Error::Internal { .. } => "Внутренняя ошибка GPU",
            });
        }));
        let lost = failure.clone();
        device.set_device_lost_callback(move |reason, message| {
            if reason == wgpu::DeviceLostReason::Unknown {
                tracing::error!(%message,"Устройство GPU потеряно");
                lost.get_or_init(|| "Устройство GPU потеряно");
            }
        });
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pipeline = Pipeline::new(&device, &queue, format);
        if let Some(error) = validation.pop().await {
            return Err(error.into());
        }

        Ok(Self {
            device,
            queue,
            format,
            pipeline,
            failure,
            backend: format!("{:?}", info.backend),
        })
    }
    fn check(&self) -> Result<(), &'static str> {
        match self.failure.get() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// Allocate an independent color attachment on the current device.
    pub fn target(&self, width: u32, height: u32) -> Result<TextureTarget, &'static str> {
        if !drawable(width, height)
            || width.max(height) > self.device.limits().max_texture_dimension_2d
        {
            return Err("Некорректный размер текстуры");
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("camera target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        self.check()?;
        Ok(TextureTarget { texture, view })
    }
    /// Submit one independent batch before reusing shared buffers for another view.
    pub fn render_to(
        &mut self,
        scene: &Renderer2D,
        target: &TextureTarget,
    ) -> Result<(), &'static str> {
        self.check()?;
        self.pipeline
            .resize(&self.queue, target.texture.width(), target.texture.height());
        let count = self.pipeline.upload(&self.device, &self.queue, scene)?;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.pipeline
            .encode(&mut encoder, &target.view, scene.background, count);
        self.queue.submit([encoder.finish()]);
        self.check()
    }
}

impl Renderer {
    /// Share the presentation device with texture-only cameras.
    pub fn context(&mut self) -> &mut GraphicsContext {
        &mut self.gpu
    }
    /// Backend label for measurements.
    pub fn backend(&self) -> &str {
        &self.gpu.backend
    }
    /// Whether a texture region can be copied into this surface.
    pub fn supports_overlay(&self) -> bool {
        self.config.usage.contains(wgpu::TextureUsages::COPY_DST)
    }
    /// Reject unsupported immediate presentation instead of silently benchmarking FIFO.
    pub fn set_vsync(&mut self, enabled: bool) -> Result<(), &'static str> {
        self.config.present_mode = if enabled {
            wgpu::PresentMode::Fifo
        } else if self.immediate {
            wgpu::PresentMode::Immediate
        } else {
            return Err("Адаптер не поддерживает Immediate. Уберите --no-vsync.");
        };
        self.resize(self.config.width, self.config.height);
        self.gpu.check()
    }
    /// Select a compatible adapter and configure a nonzero surface.
    pub async fn new(
        window: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .ok_or("Нет совместимого формата поверхности")?;
        if surface
            .get_capabilities(&adapter)
            .usages
            .contains(wgpu::TextureUsages::COPY_DST)
        {
            config.usage |= wgpu::TextureUsages::COPY_DST;
        }
        config.present_mode = wgpu::PresentMode::Fifo;
        // Some backends expose UNORM surfaces with an sRGB view.
        let formats = surface.get_capabilities(&adapter).formats;
        config.format = formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::has_srgb_suffix)
            .or_else(|| {
                formats
                    .iter()
                    .copied()
                    .find(|f| f.add_srgb_suffix().has_srgb_suffix())
            })
            .ok_or("Поверхность не поддерживает sRGB")?;
        let format = config.format.add_srgb_suffix();
        if format != config.format {
            config.view_formats.push(format);
        }
        let mut renderer = Self {
            immediate: surface
                .get_capabilities(&adapter)
                .present_modes
                .contains(&wgpu::PresentMode::Immediate),
            surface,
            gpu: GraphicsContext::create(&adapter, format).await?,
            config,
        };
        renderer.resize(width, height);
        renderer.gpu.check()?;
        Ok(renderer)
    }

    /// Pause presentation while minimized.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width;
        self.config.height = height;
        if drawable(width, height) {
            if width.max(height) > self.gpu.device.limits().max_texture_dimension_2d {
                self.gpu
                    .failure
                    .get_or_init(|| "Размер окна превышает предел поверхности GPU");
                return;
            }
            self.surface.configure(&self.gpu.device, &self.config);
            self.gpu.pipeline.resize(&self.gpu.queue, width, height);
        }
    }

    /// Clear and present once. Request recovery for transient surface errors.
    pub fn draw(&mut self) -> Result<Outcome, &'static str> {
        self.render(&Renderer2D::default())
    }

    /// Upload the ordered batch and present it in one render pass.
    pub fn render(&mut self, scene: &Renderer2D) -> Result<Outcome, &'static str> {
        self.present(scene, None)
    }

    /// Present with an optional pixel-aligned copy from an offscreen camera.
    pub fn present(
        &mut self,
        scene: &Renderer2D,
        overlay: Option<(&TextureTarget, u32, u32)>,
    ) -> Result<Outcome, &'static str> {
        self.gpu.check()?;
        if !drawable(self.config.width, self.config.height) {
            return Ok(Outcome::Idle);
        }
        let (frame, suboptimal) = match self.surface.get_current_texture() {
            Frame::Success(f) => (f, false),
            Frame::Suboptimal(f) => (f, true),
            Frame::Occluded => return Ok(Outcome::Idle),
            Frame::Timeout => {
                tracing::warn!("Истекло время ожидания кадра");
                return Ok(Outcome::Retry);
            }
            Frame::Lost => {
                self.gpu.check()?;
                tracing::warn!("Поверхность потеряна");
                return Ok(Outcome::Lost);
            }
            Frame::Outdated => {
                self.surface.configure(&self.gpu.device, &self.config);
                return Ok(Outcome::Retry);
            }
            Frame::Validation => return Err("Ошибка валидации поверхности GPU"),
        };
        self.gpu
            .pipeline
            .resize(&self.gpu.queue, self.config.width, self.config.height);
        let count = self
            .gpu
            .pipeline
            .upload(&self.gpu.device, &self.gpu.queue, scene)?;
        self.gpu.check()?;
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.gpu.format),
            ..Default::default()
        });
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        self.gpu
            .pipeline
            .encode(&mut encoder, &view, scene.background, count);
        if let Some((target, x, y)) = overlay {
            let size = target.texture.size();
            if !self.supports_overlay()
                || x.saturating_add(size.width) > self.config.width
                || y.saturating_add(size.height) > self.config.height
            {
                return Err("Недопустимая область предпросмотра");
            }
            let mut dest = frame.texture.as_image_copy();
            dest.origin = wgpu::Origin3d { x, y, z: 0 };
            encoder.copy_texture_to_texture(target.texture.as_image_copy(), dest, size);
        }
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.check()?;
        self.gpu.queue.present(frame);
        if suboptimal {
            self.surface.configure(&self.gpu.device, &self.config);
        }
        self.gpu.check()?;
        Ok(Outcome::Presented)
    }
}

#[test]
fn skip_zero_area() {
    assert!(!drawable(0, 720));
    assert!(!drawable(1280, 0));
    assert!(drawable(1280, 720));
}
