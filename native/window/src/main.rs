use enterprise_renderer::{Color, Renderer2D};
use enterprise_window::{Application, input::Input, time::Time};
use glam::Vec2;

#[derive(Default)]
struct Foundation;
impl Application for Foundation {
    const TITLE: &'static str = "Enterprise Engine • Foundation";
    const ANIMATED: bool = false;
    fn update(&mut self, _: &Input, _: &Time, _: Vec2) -> bool {
        true
    }
    fn render(&self, scene: &mut Renderer2D, _: Vec2) {
        scene.clear(Color::rgb(22, 31, 46));
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    enterprise_window::run::<Foundation>(std::env::args_os().any(|arg| arg == "--smoke"))
}
