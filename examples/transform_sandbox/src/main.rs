mod benchmark;
mod draw;
mod world;
use benchmark::Benchmark;
use clap::Parser;
use enterprise_renderer::{Camera2D, Renderer2D};
use enterprise_window::{Application, FrameStats, input::Input, time::Time};
use glam::{Vec2, vec2};
use winit::{dpi::PhysicalSize, event::MouseButton, keyboard::KeyCode};
use world::World;

#[derive(Parser, Default)]
#[command(version)]
struct Options {
    #[arg(long,default_value_t=100,value_parser=parse_count)]
    objects: usize,
    #[arg(long, default_value_t = 42)]
    seed: u64,
    #[arg(long)]
    no_vsync: bool,
    #[arg(long, conflicts_with = "smoke")]
    benchmark: bool,
    #[arg(long,default_value_t=10,value_parser=clap::value_parser!(u64).range(1..=3600))]
    duration: u64,
    #[arg(long)]
    output: Option<std::path::PathBuf>,
    #[arg(long)]
    smoke: bool,
}
fn parse_count(s: &str) -> Result<usize, String> {
    match s {
        "100" => Ok(100),
        "1000" => Ok(1000),
        "10000" => Ok(10000),
        _ => Err("Укажите 100, 1000 или 10000".into()),
    }
}
const MAP: Vec2 = vec2(288., 180.);

#[derive(Default)]
struct Sandbox {
    world: World,
    options: Options,
    benchmark: Benchmark,
    camera: Camera2D,
    map: Camera2D,
    visible: Vec<usize>,
    overview: Vec<usize>,
    grid: bool,
    boxes: bool,
    pivots: bool,
    cull: bool,
    paused: bool,
    follow: bool,
    hover: Option<usize>,
    selected: Option<usize>,
    anchor: Option<Vec2>,
}

impl Sandbox {
    fn controls(&mut self, input: &Input, dt: f32, size: Vec2) -> Vec2 {
        use KeyCode::*;
        let pressed = |k| input.is_key_pressed(k);
        let down = |k| u8::from(input.is_key_down(k)) as f32;
        for (key, n) in [(Digit1, 100), (Digit2, 1000), (Digit3, 10000)] {
            if pressed(key) && self.world.objects.len() != n {
                self.world = World::new(n, self.options.seed);
                self.selected = None;
                self.anchor = None;
            }
        }
        self.grid ^= pressed(KeyG);
        self.boxes ^= pressed(KeyB);
        self.pivots ^= pressed(KeyP);
        self.cull ^= pressed(KeyC);
        self.paused ^= pressed(Space);
        self.follow ^= pressed(KeyF);
        if pressed(KeyR) {
            self.camera = Camera2D::default();
            self.camera.resize(size);
            self.follow = false;
        }
        self.camera.rotate((down(KeyE) - down(KeyQ)) * dt * 1.35);
        let mut pan = vec2(
            down(ArrowRight) - down(ArrowLeft),
            down(ArrowDown) - down(ArrowUp),
        )
        .normalize_or_zero()
            * dt
            * 520.;
        if input.is_mouse_button_down(MouseButton::Middle) {
            pan -= input.mouse_delta();
        }
        if pan != Vec2::ZERO {
            self.follow = false;
            self.camera.translate(
                self.camera.screen_to_world(pan) - self.camera.screen_to_world(Vec2::ZERO),
            );
        }
        let scroll = input.wheel_lines().y + input.wheel_pixels().y / 80.;
        if scroll != 0. {
            self.follow = false;
            let z = self.camera.zoom() * (scroll.clamp(-8., 8.) * 0.14).exp();
            self.camera
                .zoom_at_cursor(z, input.mouse_position().unwrap_or(size * 0.5));
        }
        let speed = if down(ShiftLeft) + down(ShiftRight) > 0. {
            600.
        } else {
            300.
        };
        vec2(down(KeyD) - down(KeyA), down(KeyS) - down(KeyW)).normalize_or_zero() * speed * dt
    }
    fn picking(&mut self, input: &Input) {
        let Some(p) = input.mouse_position() else {
            self.hover = None;
            self.anchor = None;
            return;
        };
        let point = self.camera.screen_to_world(p);
        let hit = self.world.pick(point);
        self.hover = hit.map(|v| v.0);
        if input.is_mouse_button_pressed(MouseButton::Left) {
            self.selected = self.hover;
            self.anchor = hit.map(|v| v.1);
        }
        if !input.is_mouse_button_down(MouseButton::Left) {
            self.anchor = None;
        }
        if let (Some(id), Some(anchor)) = (self.selected, self.anchor) {
            self.world.drag(id, anchor, point);
        }
    }
}

impl Application for Sandbox {
    const TITLE: &'static str = concat!(
        "Enterprise Engine v",
        env!("CARGO_PKG_VERSION"),
        " — Transform Sandbox"
    );
    const SIZE: PhysicalSize<u32> = PhysicalSize::new(1440, 900);
    fn vsync(&self) -> bool {
        !self.options.no_vsync
    }
    fn update(&mut self, input: &Input, time: &Time, size: Vec2) -> bool {
        if input.is_key_pressed(KeyCode::Escape) {
            return false;
        }
        self.camera.resize(size);
        let dt = time.delta();
        let movement = if self.options.benchmark {
            Vec2::ZERO
        } else {
            self.controls(input, dt, size)
        };
        self.world
            .update(if self.paused { 0. } else { dt }, movement);
        if self.follow
            && let Some(player) = self.world.nodes.pose(self.world.player)
        {
            self.camera
                .translate(player.position - self.camera.position());
        }
        if !self.options.benchmark {
            self.picking(input);
        }
        self.world
            .visible(self.camera, self.cull, &mut self.visible);
        self.world.visible(self.map, self.cull, &mut self.overview);
        true
    }
    fn render(&self, r: &mut Renderer2D, _: Vec2) {
        self.draw_view(r, self.camera, &self.visible, false);
    }
    fn preview(&self, r: &mut Renderer2D, size: Vec2) -> Option<[u32; 4]> {
        if size.x < 640. || size.y < 400. {
            return None;
        }
        self.draw_view(r, self.map, &self.overview, true);
        Some([size.x as u32 - 312, 24, 288, 180])
    }
    fn visibility(&self, _: &Renderer2D) -> (usize, usize, f32) {
        (
            self.world.objects.len(),
            self.visible.len(),
            self.camera.zoom(),
        )
    }
    fn presented(
        &mut self,
        s: FrameStats,
        backend: &str,
        size: Vec2,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if self.options.benchmark {
            self.benchmark.sample(&self.options, s, backend, size)
        } else {
            Ok(true)
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = Options::parse();
    let smoke = options.smoke;
    let mut map = Camera2D::default();
    map.resize(MAP);
    map.set_zoom(0.08);
    let game = Sandbox {
        world: World::new(options.objects, options.seed),
        options,
        map,
        grid: true,
        cull: true,
        ..Default::default()
    };
    enterprise_window::launch(game, smoke)
}
