//! Single-window application driver for native Rust demos.
pub mod input;
pub mod time;

use enterprise_renderer::{Outcome, Renderer, Renderer2D, TextureTarget};
use glam::Vec2;
use input::Input;
use std::{
    error::Error,
    sync::Arc,
    time::{Duration, Instant},
};
use time::Time;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

const INITIAL: PhysicalSize<u32> = PhysicalSize::new(1280, 720);
const SMALL: PhysicalSize<u32> = PhysicalSize::new(800, 450);

/// Main-camera visibility counters and combined rendering work for the frame.
#[derive(Debug, Default, Clone, Copy)]
pub struct FrameStats {
    pub index: u64,
    pub delta: f32,
    pub fps: f32,
    pub frame_ms: f32,
    pub cpu_frame_ms: f64,
    pub total: usize,
    pub visible: usize,
    pub culled: usize,
    pub sprites: enterprise_renderer::sprite::SpriteStats,
    pub draws: usize,
    pub triangles: usize,
    pub cameras: usize,
    pub targets: usize,
    pub zoom: f32,
}

/// Rust-side lifecycle. All callbacks run on the window thread.
pub trait Application: Default {
    fn prepare(
        &mut self,
        _textures: &mut enterprise_renderer::texture::TextureManager,
    ) -> Result<(), Box<dyn Error>> {
        Ok(())
    }
    /// Initial title, before the first performance sample.
    const TITLE: &'static str;
    /// Initial client area in physical pixels.
    const SIZE: PhysicalSize<u32> = INITIAL;
    /// Request FIFO presentation.
    fn vsync(&self) -> bool {
        true
    }
    /// Optional second camera. Returns its screen origin and physical dimensions.
    fn preview(&self, _scene: &mut Renderer2D, _size: Vec2) -> Option<[u32; 4]> {
        None
    }
    /// Main view object counts (total, visible) and zoom.
    fn visibility(&self, scene: &Renderer2D) -> (usize, usize, f32) {
        (scene.object_count(), scene.object_count(), 1.)
    }
    /// Receive actual presentation statistics. False ends a completed run.
    fn presented(
        &mut self,
        _stats: FrameStats,
        _backend: &str,
        _size: Vec2,
    ) -> Result<bool, Box<dyn Error>> {
        Ok(true)
    }
    /// Request another frame after presentation.
    const ANIMATED: bool = true;
    /// Return false to exit without drawing another frame.
    fn update(&mut self, input: &Input, time: &Time, size: Vec2) -> bool;
    /// Append commands in painter's order.
    fn render(&self, scene: &mut Renderer2D, size: Vec2);
}

struct View {
    vsync: bool,
    target: Option<TextureTarget>,
    renderer: Renderer,
    window: Arc<Window>,
    size: PhysicalSize<u32>,
}

impl View {
    fn open(
        events: &ActiveEventLoop,
        title: &str,
        initial: PhysicalSize<u32>,
        vsync: bool,
    ) -> Result<Self, Box<dyn Error>> {
        let window = Arc::new(
            events.create_window(
                Window::default_attributes()
                    .with_title(title)
                    .with_inner_size(initial)
                    .with_resizable(true),
            )?,
        );
        let size = window.inner_size();
        let mut renderer =
            pollster::block_on(Renderer::new(window.clone(), size.width, size.height))?;
        renderer.set_vsync(vsync)?;
        window.request_redraw();
        Ok(Self {
            vsync,
            target: None,
            renderer,
            window,
            size,
        })
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        if self.size != size {
            self.size = size;
            self.renderer.resize(size.width, size.height);
        }
        if self.visible() {
            self.window.request_redraw();
        }
    }

    fn visible(&self) -> bool {
        self.size.width > 0 && self.size.height > 0
    }
}

#[derive(Default)]
struct App<A> {
    view: Option<View>,
    game: A,
    input: Input,
    time: Time,
    scene: Renderer2D,
    preview: Renderer2D,
    last_title: Duration,
    failures: u8,
    occluded: bool,
    probe: Option<Instant>,
    error: Option<Box<dyn Error>>,
    deadline: Option<Instant>,
    resized: bool,
    complete: bool,
}

impl<A: Application> App<A> {
    fn fail(&mut self, events: &ActiveEventLoop, error: Box<dyn Error>) {
        tracing::error!(%error,"application error");
        self.error = Some(error);
        events.exit();
    }

    fn redraw(&mut self, events: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        let Some(view) = self.view.as_mut() else {
            return Ok(());
        };
        if !view.visible() || self.occluded {
            return Ok(());
        }
        self.probe = None;
        let size = Vec2::new(view.size.width as f32, view.size.height as f32);
        let started = Instant::now();
        self.time.tick(started);
        if !self.game.update(&self.input, &self.time, size) {
            events.exit();
            return Ok(());
        }
        if view.vsync != self.game.vsync() {
            match view.renderer.set_vsync(self.game.vsync()) {
                Ok(()) => {}
                Err(e) => tracing::warn!("{e}"),
            }
            view.vsync = self.game.vsync();
        }
        self.scene.begin_frame();
        self.game.render(&mut self.scene, size);
        let mut draws = self.scene.draw_calls();
        let mut triangles = self.scene.triangles();
        self.preview.begin_frame();
        let overlay = if view.renderer.supports_overlay()
            && let Some([x, y, w, h]) = self.game.preview(&mut self.preview, size)
        {
            if view
                .target
                .as_ref()
                .is_none_or(|t| t.texture().width() != w || t.texture().height() != h)
            {
                view.target = Some(view.renderer.context().target(w, h)?);
            }
            let t = view.target.as_ref().ok_or("Нет текстуры")?;
            view.renderer.context().render_to(&self.preview, t)?;
            draws += self.preview.draw_calls();
            triangles += self.preview.triangles();
            Some((t, x, y))
        } else {
            None
        };
        let count = 1 + usize::from(overlay.is_some());
        let outcome = view.renderer.present(&self.scene, overlay)?;
        self.input.end_frame();
        match outcome {
            Outcome::Presented => {
                self.failures = 0;
                let (total, visible, zoom) = self.game.visibility(&self.scene);
                let stats = FrameStats {
                    index: self.time.frame_count(),
                    delta: self.time.delta(),
                    fps: self.time.fps(),
                    frame_ms: self.time.frame_ms(),
                    cpu_frame_ms: started.elapsed().as_secs_f64() * 1000.,
                    total,
                    visible,
                    culled: total.saturating_sub(visible),
                    sprites: self.scene.sprite_stats(),
                    draws,
                    triangles,
                    cameras: count,
                    targets: count,
                    zoom,
                };
                if !self.game.presented(stats, view.renderer.backend(), size)? {
                    events.exit();
                    return Ok(());
                }
                if A::ANIMATED
                    && self.time.elapsed() - self.last_title >= Duration::from_millis(250)
                    && self.time.fps() > 0.0
                {
                    self.last_title = self.time.elapsed();
                    let title = format!(
                        "{} | FPS: {:.0} | {:.2} ms | Objects: {total} | Visible: {visible} | Culled: {} | Draws: {draws} | Zoom: {zoom:.2}x",
                        A::TITLE,
                        stats.fps,
                        stats.frame_ms,
                        stats.culled
                    );
                    let title = if stats.sprites.submitted > 0 {
                        format!("{title} | Batches: {}", stats.sprites.batches)
                    } else {
                        title
                    };
                    view.window.set_title(&title);
                    if self.deadline.is_some() {
                        tracing::info!(%title);
                    }
                }
                if self.deadline.is_some() {
                    if !self.resized {
                        tracing::info!(size=?view.size,"present");
                        self.resized = true;
                        if let Some(size) = view.window.request_inner_size(SMALL) {
                            view.resize(size);
                        }
                    } else if view.size == SMALL && (!A::ANIMATED || self.time.fps() > 0.0) {
                        tracing::info!(size=?view.size,"present");
                        self.complete = true;
                        events.exit();
                        return Ok(());
                    }
                }
                if A::ANIMATED {
                    view.window.request_redraw();
                }
            }
            Outcome::Retry | Outcome::Lost => {
                self.failures += 1;
                tracing::warn!(?outcome, attempt = self.failures, "surface recovery");
                if self.failures > 4 {
                    return Err("Не удалось восстановить поверхность".into());
                }
                if outcome == Outcome::Lost {
                    // Drop the surface first, keeping the OS window and game state.
                    let Some(View { window, size, .. }) = self.view.take() else {
                        return Ok(());
                    };
                    let mut renderer =
                        pollster::block_on(Renderer::new(window.clone(), size.width, size.height))?;
                    window.request_redraw();
                    renderer.set_vsync(self.game.vsync())?;
                    self.game.prepare(renderer.context().textures())?;
                    self.view = Some(View {
                        vsync: self.game.vsync(),
                        target: None,
                        renderer,
                        window,
                        size,
                    });
                    self.time.reset_clock();
                } else {
                    view.window.request_redraw();
                }
            }
            Outcome::Idle => {
                self.time.reset_clock();
                // A backend can report occlusion without a matching OS notification.
                self.probe = Some(Instant::now() + Duration::from_millis(250));
            }
        }
        Ok(())
    }
}

impl<A: Application> ApplicationHandler for App<A> {
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let now = Instant::now();
        if self.deadline.is_some_and(|deadline| now >= deadline) {
            self.fail(events, "Истекло время проверки окна".into());
            return;
        }
        if self.probe.is_some_and(|when| now >= when) {
            self.probe = None;
            if let Some(view) = &self.view {
                view.window.request_redraw();
            }
        }
        let wake = self.deadline.into_iter().chain(self.probe).min();
        events.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.view.is_none() {
            self.occluded = false;
            match View::open(events, A::TITLE, A::SIZE, self.game.vsync()) {
                Ok(mut view) => match self.game.prepare(view.renderer.context().textures()) {
                    Ok(()) => self.view = Some(view),
                    Err(e) => self.fail(events, e),
                },
                Err(e) => self.fail(events, e),
            }
        }
    }
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.view = None;
        self.time.reset_clock();
        self.input.reset();
    }
    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(view) = self.view.as_mut() else {
            return;
        };
        if view.window.id() != id {
            return;
        }
        self.input.handle(&event);
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) => {
                view.resize(size);
                if !view.visible() {
                    self.time.reset_clock();
                    self.input.reset();
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => view.resize(view.window.inner_size()),
            WindowEvent::Occluded(hidden) => {
                self.occluded = hidden;
                self.time.reset_clock();
                if hidden {
                    self.input.reset();
                } else {
                    view.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = self.redraw(events) {
                    self.fail(events, error);
                }
            }
            _ => {}
        }
    }
}

/// Run until close, application exit, fatal error, or completion of a resize smoke test.
pub fn run<A: Application>(smoke: bool) -> Result<(), Box<dyn Error>> {
    launch(A::default(), smoke)
}

/// Start a configured application.
pub fn launch<A: Application>(game: A, smoke: bool) -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt()
        .with_ansi(false)
        .try_init()
        .map_err(|e| e.to_string())?;
    let mut app = App::<A> {
        game,
        deadline: smoke.then(|| Instant::now() + Duration::from_secs(20)),
        ..Default::default()
    };
    EventLoop::new()?.run_app(&mut app)?;
    if let Some(error) = app.error {
        return Err(error);
    }
    if smoke && !app.complete {
        return Err("Проверка изменения размера прервана".into());
    }
    Ok(())
}
