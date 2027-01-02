use clap::{Parser, ValueEnum};
use enterprise_renderer::{
    Camera2D, Color, Rect, Renderer2D,
    sprite::{Atlas, Sprite},
    texture::TextureManager,
};
use enterprise_window::{Application, FrameStats, input::Input, time::Time};
use glam::{Vec2, vec2};
use std::{cell::RefCell, path::Path, time::Instant};
use winit::{dpi::PhysicalSize, event::MouseButton, keyboard::KeyCode::*};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Debug, Clone, Copy, PartialEq, ValueEnum)]
enum Mode {
    #[default]
    Atlas,
    Single,
    Multi,
}
#[derive(Parser, Default)]
struct Options {
    #[arg(long,default_value_t=1000,value_parser=clap::value_parser!(u32).range(100..=10000))]
    objects: u32,
    #[arg(long, value_enum, default_value = "atlas")]
    mode: Mode,
    #[arg(long)]
    no_vsync: bool,
    #[arg(long)]
    no_cull: bool,
    #[arg(long)]
    linear: bool,
    #[arg(long)]
    smoke: bool,
    #[arg(long)]
    benchmark: bool,
    #[arg(long,default_value_t=5,value_parser=clap::value_parser!(u32).range(1..=600))]
    duration: u32,
    #[arg(long)]
    output: Option<std::path::PathBuf>,
}
#[derive(Default)]
struct Sandbox {
    options: Options,
    tiles: Vec<Sprite>,
    sprites: RefCell<Vec<Sprite>>,
    camera: Camera2D,
    player: Vec2,
    follow: bool,
    grid: bool,
    boxes: bool,
    start: Option<Instant>,
    last: Option<Instant>,
    samples: Vec<f64>,
}
const NAMES: [&str; 8] = [
    "oak", "ash", "bush", "rock", "flowers", "hero", "mushroom", "fern",
];
impl Sandbox {
    fn populate(&mut self) {
        let sprites = self.sprites.get_mut();
        sprites.clear();
        let single = self.options.mode == Mode::Single;
        if !single {
            let mut grass = self.tiles[8];
            grass.layer = -1;
            grass.size = vec2(2048., 1280.);
            grass.pivot = grass.size * 0.5;
            sprites.push(grass)
        }
        let mut seed = 42u32;
        let mut random = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed as f32 / u32::MAX as f32
        };
        let count = self.options.objects as usize;
        for i in sprites.len()..count - 1 {
            let radius = if i < 95 {
                1.
            } else {
                (self.options.objects as f32 / 450.).sqrt().max(1.)
            };
            let mut p = vec2(random() - 0.5, random() - 0.5) * vec2(1870., 1120.) * radius;
            let kind = if single {
                0
            } else if i < 95 {
                (i % 4).min(2)
            } else {
                [4, 6, 7, 7, 4, 3, 7, 2, 7, 4][i % 10]
            };
            if kind < 4 && (p.x - 96. * (p.y / 140.).sin()).abs() < 120. {
                p.x += if p.x > 0. { 190. } else { -190. }
            }
            if kind < 4 && (p.y - 48. * (p.x / 152.).sin()).abs() < 120. {
                p.y += if p.y > 0. { 190. } else { -190. }
            }
            let mut s = self.tiles[kind];
            let scale = if kind < 2 {
                3. + random()
            } else {
                2. + random()
            };
            s.size = Vec2::splat(48. * scale.round());
            s.pivot = s.size * vec2(0.5, 0.875);
            s.transform.translation = p.round();
            s.flip[0] = random() > 0.5;
            s.order = p.y as i32;
            sprites.push(s)
        }
        let mut hero = self.tiles[5];
        hero.layer = 0;
        hero.size = Vec2::splat(144.);
        hero.pivot = vec2(72., 126.);
        hero.order = self.player.y as i32;
        hero.transform.translation = self.player;
        sprites.push(hero)
    }
}
impl Application for Sandbox {
    const TITLE: &'static str = "Enterprise Engine v0.0.4 — Sprite Sandbox";
    const SIZE: PhysicalSize<u32> = PhysicalSize::new(1440, 900);
    fn vsync(&self) -> bool {
        !self.options.no_vsync
    }
    fn prepare(&mut self, m: &mut TextureManager) -> Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        self.tiles.clear();
        let sheet = m.load(root.join("forest.png"))?;
        let atlas = Atlas::json(include_str!("../assets/forest.json"), sheet.size())?;
        for name in NAMES {
            let mut s = Sprite::new(sheet);
            match self.options.mode {
                Mode::Atlas => s.source = Some(atlas.named(name).ok_or("Atlas region")?),
                Mode::Multi => {
                    s = Sprite::new(
                        m.load(root.join(format!("{name}.png")))
                            .unwrap_or_else(|e| {
                                eprintln!("{name}: {e}");
                                m.missing()
                            }),
                    )
                }
                Mode::Single => s = Sprite::new(m.load(root.join("oak.png"))?),
            }
            self.tiles.push(s)
        }
        self.tiles
            .push(Sprite::new(m.load(root.join("meadow.png"))?));
        self.populate();
        Ok(())
    }
    fn update(&mut self, input: &Input, time: &Time, size: Vec2) -> bool {
        let key = |k| input.is_key_pressed(k);
        if key(Escape) {
            return false;
        }
        self.camera.resize(size);
        if !self.options.benchmark {
            for (k, n) in [(Digit1, 100), (Digit2, 1000), (Digit3, 10000)] {
                if key(k) {
                    self.options.objects = n;
                    self.populate()
                }
            }
            self.grid ^= key(KeyG);
            self.boxes ^= key(KeyB);
            self.follow ^= key(KeyF);
            self.options.no_cull ^= key(KeyC);
            self.options.linear ^= key(KeyT);
            self.options.no_vsync ^= key(KeyV);
            if key(KeyR) {
                self.camera = Camera2D::default();
                self.camera.resize(size);
                self.follow = false
            }
            let down = |k| input.is_key_down(k) as u8 as f32;
            let dir = vec2(down(KeyD) - down(KeyA), down(KeyS) - down(KeyW)).normalize_or_zero();
            self.player += dir
                * time.delta()
                * if down(ShiftLeft) + down(ShiftRight) > 0. {
                    500.
                } else {
                    230.
                };
            if input.is_mouse_button_down(MouseButton::Middle) {
                self.follow = false;
                self.camera
                    .translate(-input.mouse_delta() / self.camera.zoom())
            }
            let d = input.wheel_lines().y + input.wheel_pixels().y / 80.;
            if d != 0. {
                self.camera.zoom_at_cursor(
                    self.camera.zoom() * (d.clamp(-6., 6.) * 0.15).exp(),
                    input.mouse_position().unwrap_or(size * 0.5),
                )
            }
            if self.follow {
                self.camera.translate(self.player - self.camera.position())
            }
        }
        for s in self.sprites.get_mut() {
            s.sampling.linear = self.options.linear;
            if s.texture == self.tiles[5].texture
                && s.source == self.tiles[5].source
                && self.options.mode != Mode::Single
            {
                s.transform.translation = self.player.round();
                s.order = self.player.y as i32
            }
        }
        true
    }
    fn render(&self, r: &mut Renderer2D, size: Vec2) {
        r.clear(Color::rgb(104, 150, 87));
        r.camera(self.camera);
        let mut sprites = self.sprites.borrow_mut();
        if let Err(e) = r.sprites(&mut sprites, !self.options.no_cull) {
            eprintln!("{e}")
        }
        let mut outline = |p: Vec2, sz: Vec2, c| {
            for q in [p, p + sz] {
                r.draw_rect(Rect::new(p.x, q.y, sz.x, 1.), c);
                r.draw_rect(Rect::new(q.x, p.y, 1., sz.y), c)
            }
        };
        if self.boxes {
            for s in sprites.iter() {
                outline(
                    self.camera
                        .world_to_screen(s.transform.translation - s.pivot),
                    s.size * self.camera.zoom(),
                    Color::rgba(255, 230, 110, 130),
                )
            }
        }
        if self.grid {
            let step = (64. * self.camera.zoom()).max(12.);
            let origin = self
                .camera
                .world_to_screen(Vec2::ZERO)
                .rem_euclid(Vec2::splat(step));
            for x in 0..=(size.x / step) as i32 {
                r.draw_rect(
                    Rect::new(origin.x + x as f32 * step, 0., 1., size.y),
                    Color::rgba(255, 255, 255, 60),
                )
            }
            for y in 0..=(size.y / step) as i32 {
                r.draw_rect(
                    Rect::new(0., origin.y + y as f32 * step, size.x, 1.),
                    Color::rgba(255, 255, 255, 60),
                )
            }
        }
    }
    fn visibility(&self, r: &Renderer2D) -> (usize, usize, f32) {
        let s = r.sprite_stats();
        (s.submitted, s.rendered, self.camera.zoom())
    }
    fn presented(&mut self, s: FrameStats, backend: &str, size: Vec2) -> Result<bool> {
        if !self.options.benchmark {
            return Ok(true);
        }
        let now = Instant::now();
        if now
            .duration_since(*self.start.get_or_insert(now))
            .as_secs_f64()
            < 1.
        {
            return Ok(true);
        }
        if let Some(last) = self.last.replace(now) {
            self.samples
                .push(now.duration_since(last).as_secs_f64() * 1000.)
        }
        if self.start.unwrap().elapsed().as_secs_f64() < 1. + self.options.duration as f64
            || self.samples.is_empty()
        {
            return Ok(true);
        }
        self.samples.sort_by(f64::total_cmp);
        let n = self.samples.len();
        let avg = self.samples.iter().sum::<f64>() / n as f64;
        let pct = |p: usize| self.samples[(n * p).div_ceil(100) - 1];
        let data = serde_json::json!({"backend":backend,"size":size.to_array(),"mode":format!("{:?}",self.options.mode),"culling":!self.options.no_cull,"linear":self.options.linear,"vsync":self.vsync(),"warmup_s":1,"duration_s":self.options.duration,"frames":n,"fps":1000./avg,"avg_ms":avg,"p95_ms":pct(95),"p99_ms":pct(99),"sprites":s.total,"visible":s.visible,"draws":s.draws,"batches":s.sprites.batches,"textures":s.sprites.textures,"switches":s.sprites.switches,"upload_bytes":s.sprites.upload_bytes});
        println!("{data}");
        if let Some(path) = &self.options.output {
            std::fs::write(path, serde_json::to_string_pretty(&data)?)?
        }
        Ok(false)
    }
}
fn main() -> Result<()> {
    let options = Options::parse();
    let smoke = options.smoke;
    enterprise_window::launch(
        Sandbox {
            options,
            ..Default::default()
        },
        smoke,
    )
}
