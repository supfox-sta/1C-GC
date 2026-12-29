//! Sandbox artwork in a centered 1280 × 720 reference frame.
use super::SIDE;
use enterprise_renderer::{Color, Rect, Renderer2D, Transform2D};
use glam::{Vec2, vec2};

pub fn draw(scene: &mut Renderer2D, size: Vec2, angle: f32, player: Vec2) {
    let scale = (size / vec2(1280., 720.)).min_element();
    let origin = (size - vec2(1280., 720.) * scale) * 0.5;
    let point = |x, y| origin + vec2(x, y) * scale;
    let rect = |x, y, w, h| {
        let p = point(x, y);
        Rect::new(p.x, p.y, w * scale, h * scale)
    };
    let violet = Color::rgb(139, 92, 246);
    let cyan = Color::rgb(34, 211, 238);
    let slate = Color::rgb(39, 39, 47);
    scene.clear(Color::rgb(16, 16, 20));

    // Registration marks and a dashed centreline leave the play area open.
    for (x, dx) in [(56., 1.), (1224., -1.)] {
        for (y, dy) in [(52., 1.), (668., -1.)] {
            scene.draw_rect(rect(x + dx * 24. - 24., y - 2., 48., 4.), slate);
            scene.draw_rect(rect(x - 2., y + dy * 24. - 24., 4., 48.), slate);
        }
    }
    for i in 0..15 {
        scene.draw_rect(rect(639., 74. + i as f32 * 40., 2., 12.), slate);
    }
    for (x, y, w, h) in [
        (148., 170., 208., 22.),
        (148., 192., 22., 84.),
        (924., 528., 208., 22.),
        (1110., 444., 22., 84.),
        (440., 482., 36., 92.),
        (804., 146., 36., 92.),
    ] {
        scene.draw_rect(rect(x, y, w, h), slate);
    }
    scene.draw_rect(rect(148., 170., 54., 22.), violet);
    scene.draw_rect(rect(1078., 528., 54., 22.), cyan);
    scene.draw_triangle(
        [point(268., 436.), point(208., 536.), point(328., 536.)],
        cyan,
    );
    scene.draw_rect(rect(268., 506., 108., 72.), Color::rgba(139, 92, 246, 136));
    scene.draw_transformed(
        rect(952., 176., 96., 96.),
        Transform2D {
            rotation: angle,
            scale: Vec2::splat(1.08),
            ..Default::default()
        },
        violet,
    );
    scene.draw_rect(
        Rect::new(player.x, player.y, SIDE, SIDE),
        Color::rgb(245, 245, 245),
    );
}
