mod scene;
use enterprise_renderer::Renderer2D;
use enterprise_window::{Application, input::Input, time::Time};
use glam::Vec2;
use winit::keyboard::KeyCode;

const SIDE: f32 = 64.0;

#[derive(Default)]
struct Sandbox {
    player: Option<Vec2>,
    angle: f32,
}

fn bounds(size: Vec2) -> Vec2 {
    (size - Vec2::splat(SIDE)).max(Vec2::ZERO)
}

fn advance(position: Vec2, direction: Vec2, boost: bool, dt: f32, size: Vec2) -> Vec2 {
    let speed = if boost { 600.0 } else { 300.0 };
    (position + direction.normalize_or_zero() * speed * dt).clamp(Vec2::ZERO, bounds(size))
}

impl Application for Sandbox {
    const TITLE: &'static str = "Enterprise Engine — Rendering Sandbox";

    fn update(&mut self, input: &Input, time: &Time, size: Vec2) -> bool {
        use KeyCode::*;
        if input.is_key_pressed(Escape) {
            return false;
        }
        let down = |key| u8::from(input.is_key_down(key)) as f32;
        let direction = Vec2::new(down(KeyD) - down(KeyA), down(KeyS) - down(KeyW));
        let boost = input.is_key_down(ShiftLeft) || input.is_key_down(ShiftRight);
        self.player = Some(match self.player {
            Some(pos) if !input.is_key_pressed(KeyR) => {
                advance(pos, direction, boost, time.delta(), size)
            }
            _ => bounds(size) * 0.5,
        });
        self.angle = (self.angle + time.delta() * 0.48) % std::f32::consts::TAU;
        true
    }

    fn render(&self, scene: &mut Renderer2D, size: Vec2) {
        scene::draw(
            scene,
            size,
            self.angle,
            self.player.unwrap_or_else(|| bounds(size) * 0.5),
        );
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    enterprise_window::run::<Sandbox>(std::env::args_os().any(|arg| arg == "--smoke"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagonal_has_same_speed() {
        let size = Vec2::splat(900.);
        for direction in [Vec2::X, Vec2::Y, Vec2::ONE] {
            let step = advance(Vec2::ZERO, direction, false, 0.1, size);
            assert!((step.length() - 30.).abs() < 0.001);
            assert_eq!(advance(Vec2::ZERO, direction, true, 0.1, size), step * 2.);
        }
    }
    #[test]
    fn frame_rate_independent() {
        for fps in [30, 60, 144] {
            let end = (0..fps).fold(Vec2::ZERO, |p, _| {
                advance(p, Vec2::X, false, 1. / fps as f32, Vec2::splat(900.))
            });
            assert!((end.x - 300.).abs() < 0.001);
        }
    }
    #[test]
    fn resize_and_edges() {
        let size = Vec2::new(32., 80.);
        assert_eq!(
            advance(Vec2::splat(100.), Vec2::ZERO, false, 0., size),
            Vec2::new(0., 16.)
        );
        assert_eq!(advance(Vec2::ZERO, -Vec2::ONE, true, 0.1, size), Vec2::ZERO);
        assert_eq!(bounds(Vec2::ZERO), Vec2::ZERO);
    }
    #[test]
    fn demo_builds_geometry_without_gpu() {
        let mut game = Sandbox::default();
        let size = Vec2::new(1280., 720.);
        assert!(game.update(&Input::default(), &Time::default(), size));
        assert_eq!(game.player, Some(Vec2::new(608., 328.)));
        let mut scene = Renderer2D::default();
        game.render(&mut scene, size);
        assert!(scene.object_count() >= 8);
    }
}
