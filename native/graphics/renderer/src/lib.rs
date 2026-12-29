//! One surface, one queue. No dependency on window events or the compiler.
#[cfg(all(test, feature = "gpu-tests"))]
mod gpu_tests;
mod pipeline;
mod scene;

use pipeline::Pipeline;
pub use scene::{Color, Rect, Renderer2D, Transform2D, Vertex2D};
use std::sync::{Arc, OnceLock};
use wgpu::CurrentSurfaceTexture as Frame;

/// Owns the surface and its device for one window.
pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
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

impl Renderer {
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
        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .ok_or("Нет совместимого формата поверхности")?;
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
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pipeline = Pipeline::new(&device, format);
        if let Some(error) = validation.pop().await {
            return Err(error.into());
        }
        let mut renderer = Self {
            surface,
            device,
            queue,
            config,
            format,
            pipeline,
            failure,
        };
        renderer.resize(width, height);
        renderer.check()?;
        Ok(renderer)
    }

    fn check(&self) -> Result<(), &'static str> {
        match self.failure.get() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// Pause presentation while minimized.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width;
        self.config.height = height;
        if drawable(width, height) {
            if width.max(height) > self.device.limits().max_texture_dimension_2d {
                self.failure
                    .get_or_init(|| "Размер окна превышает предел поверхности GPU");
                return;
            }
            self.surface.configure(&self.device, &self.config);
            self.pipeline.resize(&self.queue, width, height);
        }
    }

    /// Clear and present once. Request recovery for transient surface errors.
    pub fn draw(&mut self) -> Result<Outcome, &'static str> {
        self.render(&Renderer2D::default())
    }

    /// Upload the ordered batch and present it in one render pass.
    pub fn render(&mut self, scene: &Renderer2D) -> Result<Outcome, &'static str> {
        self.check()?;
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
                self.check()?;
                tracing::warn!("Поверхность потеряна");
                return Ok(Outcome::Lost);
            }
            Frame::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(Outcome::Retry);
            }
            Frame::Validation => return Err("Ошибка валидации поверхности GPU"),
        };
        let count = self.pipeline.upload(&self.device, &self.queue, scene)?;
        self.check()?;
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.format),
            ..Default::default()
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.pipeline
            .encode(&mut encoder, &view, scene.background, count);
        self.queue.submit([encoder.finish()]);
        self.check()?;
        self.queue.present(frame);
        if suboptimal {
            self.surface.configure(&self.device, &self.config);
        }
        self.check()?;
        Ok(Outcome::Presented)
    }
}

#[test]
fn skip_zero_area() {
    assert!(!drawable(0, 720));
    assert!(!drawable(1280, 0));
    assert!(drawable(1280, 720));
}
