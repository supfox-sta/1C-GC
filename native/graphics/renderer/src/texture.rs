//! CPU data and device-owned sRGB texture storage.
use std::{
    collections::HashMap,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use wgpu::*;
const LIMIT: u64 = 64 << 20;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[derive(Debug)]
pub struct Pixels {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}
impl Pixels {
    pub fn rgba(width: u32, height: u32, rgba: Vec<u8>) -> Result<Self> {
        let bytes = u64::from(width) * u64::from(height);
        if bytes == 0 || bytes > LIMIT / 4 || bytes * 4 != rgba.len() as u64 {
            return Err("Invalid RGBA dimensions".into());
        }
        Ok(Self {
            width,
            height,
            rgba,
        })
    }
    pub fn decode(data: &[u8]) -> Result<Self> {
        if data.len() as u64 > LIMIT {
            return Err("Image exceeds 64 MiB".into());
        }
        let mut reader = image::ImageReader::new(Cursor::new(data)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(LIMIT);
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        reader.limits(limits);
        let decoder = reader.into_decoder()?;
        use image::ImageDecoder;
        let (w, h) = decoder.dimensions();
        if u64::from(w) * u64::from(h) > LIMIT / 4 || decoder.total_bytes() > LIMIT {
            return Err("Image too large".into());
        }
        Self::rgba(
            w,
            h,
            image::DynamicImage::from_decoder(decoder)?
                .into_rgba8()
                .into_raw(),
        )
    }
    pub fn size(&self) -> [u32; 2] {
        [self.width, self.height]
    }
}
#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
pub struct TextureHandle {
    pub(crate) id: u64,
    pub(crate) size: [u32; 2],
}
impl TextureHandle {
    pub fn size(self) -> [u32; 2] {
        self.size
    }
}
#[derive(Clone, Copy, Debug, Default, Hash, Eq, PartialEq)]
pub enum Address {
    #[default]
    Clamp,
    Repeat,
    Mirror,
}
#[derive(Clone, Copy, Debug, Default, Hash, Eq, PartialEq)]
pub struct Sampling {
    pub linear: bool,
    pub address: Address,
}
#[derive(Debug, Clone)]
pub struct Metadata {
    pub size: [u32; 2],
    pub format: TextureFormat,
    pub source: Option<PathBuf>,
}
struct Texture2D {
    view: TextureView,
    metadata: Metadata,
    groups: HashMap<Sampling, BindGroup>,
}
pub struct TextureManager {
    device: Device,
    queue: Queue,
    pub(crate) layout: BindGroupLayout,
    textures: HashMap<TextureHandle, Texture2D>,
    paths: HashMap<PathBuf, TextureHandle>,
    samplers: HashMap<Sampling, Sampler>,
    defaults: Vec<TextureHandle>,
}
impl TextureManager {
    pub(crate) fn new(device: &Device, queue: &Queue) -> Self {
        let entry = |binding, ty| BindGroupLayoutEntry {
            binding,
            ty,
            visibility: ShaderStages::FRAGMENT,
            count: None,
        };
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("sprites"),
            entries: &[
                entry(
                    0,
                    BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(1, BindingType::Sampler(SamplerBindingType::Filtering)),
            ],
        });
        let mut m = Self {
            device: device.clone(),
            queue: queue.clone(),
            layout,
            textures: HashMap::new(),
            paths: HashMap::new(),
            samplers: HashMap::new(),
            defaults: vec![],
        };
        for (a, b) in [
            ([255; 4], [255; 4]),
            ([0; 4], [0; 4]),
            ([255, 0, 255, 255], [0, 0, 0, 255]),
            ([180, 180, 180, 255], [90, 90, 90, 255]),
        ] {
            let h = m
                .create(&Pixels {
                    width: 2,
                    height: 2,
                    rgba: [a, b, b, a].concat(),
                })
                .expect("2x2 supported");
            m.defaults.push(h)
        }
        m
    }
    pub fn white(&self) -> TextureHandle {
        self.defaults[0]
    }
    pub fn transparent(&self) -> TextureHandle {
        self.defaults[1]
    }
    pub fn missing(&self) -> TextureHandle {
        self.defaults[2]
    }
    pub fn checkerboard(&self) -> TextureHandle {
        self.defaults[3]
    }
    pub fn metadata(&self, h: TextureHandle) -> Option<&Metadata> {
        self.textures.get(&h).map(|t| &t.metadata)
    }
    pub fn usage(&self) -> (usize, u64) {
        (
            self.textures.len(),
            self.textures
                .keys()
                .map(|h| u64::from(h.size[0]) * u64::from(h.size[1]) * 4)
                .sum(),
        )
    }
    pub fn load(&mut self, path: impl AsRef<Path>) -> Result<TextureHandle> {
        let path = path.as_ref().canonicalize()?;
        if let Some(&h) = self.paths.get(&path) {
            return Ok(h);
        }
        let mut data = vec![];
        std::fs::File::open(&path)?
            .take(LIMIT + 1)
            .read_to_end(&mut data)?;
        let h = self.create(&Pixels::decode(&data)?)?;
        self.textures.get_mut(&h).unwrap().metadata.source = Some(path.clone());
        self.paths.insert(path, h);
        Ok(h)
    }
    pub fn release(&mut self, h: TextureHandle) -> bool {
        if self.defaults.contains(&h) {
            return false;
        }
        if let Some(t) = self.textures.remove(&h) {
            if let Some(path) = t.metadata.source {
                self.paths.remove(&path);
            }
            true
        } else {
            false
        }
    }
    pub fn create(&mut self, p: &Pixels) -> Result<TextureHandle> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if p.width.max(p.height) > self.device.limits().max_texture_dimension_2d {
            return Err("GPU texture limit".into());
        }
        let h = TextureHandle {
            id: NEXT
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |i| i.checked_add(1))
                .map_err(|_| "Texture IDs exhausted")?,
            size: p.size(),
        };
        let size = Extent3d {
            width: p.width,
            height: p.height,
            depth_or_array_layers: 1,
        };
        let format = TextureFormat::Rgba8UnormSrgb;
        let tex = self.device.create_texture(&TextureDescriptor {
            label: None,
            size,
            format,
            dimension: TextureDimension::D2,
            sample_count: 1,
            mip_level_count: 1,
            view_formats: &[],
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            texture_binding_view_dimension: None,
        });
        self.queue.write_texture(
            tex.as_image_copy(),
            &p.rgba,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(p.width * 4),
                rows_per_image: None,
            },
            size,
        );
        self.textures.insert(
            h,
            Texture2D {
                view: tex.create_view(&Default::default()),
                metadata: Metadata {
                    size: h.size,
                    format,
                    source: None,
                },
                groups: HashMap::new(),
            },
        );
        Ok(h)
    }
    pub(crate) fn bind(&mut self, h: TextureHandle, s: Sampling) -> Option<&BindGroup> {
        let t = self.textures.get_mut(&h)?;
        Some(t.groups.entry(s).or_insert_with(|| {
            let sampler = self.samplers.entry(s).or_insert_with(|| {
                let mode = match s.address {
                    Address::Clamp => AddressMode::ClampToEdge,
                    Address::Repeat => AddressMode::Repeat,
                    Address::Mirror => AddressMode::MirrorRepeat,
                };
                let filter = if s.linear {
                    FilterMode::Linear
                } else {
                    FilterMode::Nearest
                };
                self.device.create_sampler(&SamplerDescriptor {
                    address_mode_u: mode,
                    address_mode_v: mode,
                    min_filter: filter,
                    mag_filter: filter,
                    ..Default::default()
                })
            });
            self.device.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &self.layout,
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: BindingResource::TextureView(&t.view),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::Sampler(sampler),
                    },
                ],
            })
        }))
    }
}
#[test]
fn decoding() {
    for fmt in [image::ImageFormat::Png, image::ImageFormat::Jpeg] {
        let mut data = Cursor::new(vec![]);
        image::RgbImage::new(3, 5).write_to(&mut data, fmt).unwrap();
        assert_eq!(Pixels::decode(data.get_ref()).unwrap().size(), [3, 5]);
        assert!(Pixels::decode(&data.get_ref()[..10]).is_err());
    }
    assert!(Pixels::rgba(u32::MAX, u32::MAX, vec![]).is_err());
}
