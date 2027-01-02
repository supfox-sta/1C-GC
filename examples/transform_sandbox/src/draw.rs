use crate::{Sandbox, world::*};
use enterprise_renderer::{Aabb, Camera2D, Color, Rect, Renderer2D, Transform2D};
use glam::{Vec2, vec2};
const X: Color = Color::rgb(239, 68, 68);
const Y: Color = Color::rgb(34, 197, 94);
const MARK: Color = Color::rgb(251, 191, 36);

fn line(r: &mut Renderer2D, a: Vec2, b: Vec2, w: f32, color: Color) {
    let d = b - a;
    if d.length_squared() < 0.0001 {
        return;
    }
    let center = (a + b) * 0.5;
    r.draw_transformed(
        Rect::new(
            center.x - d.length() * 0.5,
            center.y - w * 0.5,
            d.length(),
            w,
        ),
        Transform2D {
            rotation: d.to_angle(),
            ..Default::default()
        },
        color,
    );
}
fn outline(r: &mut Renderer2D, p: [Vec2; 4], width: f32, color: Color) {
    for i in 0..4 {
        line(r, p[i], p[(i + 1) % 4], width, color);
    }
}
fn corners(a: Vec2, b: Vec2) -> [Vec2; 4] {
    [a, vec2(b.x, a.y), b, vec2(a.x, b.y)]
}
fn grid(r: &mut Renderer2D, c: Camera2D) {
    let bounds = c.bounds();
    let step = 50. * 2f32.powf((25. / (50. * c.zoom())).log2().ceil());
    for axis in [Vec2::X, Vec2::Y] {
        let perpendicular = Vec2::ONE - axis;
        let lo = (bounds.min.dot(axis) / step).floor();
        let count = ((bounds.max - bounds.min).dot(axis) / step).ceil() as usize + 2;
        for i in 0..count {
            let k = lo + i as f32;
            let col = if k == 0. {
                if axis == Vec2::X { Y } else { X }
            } else if k % 5. == 0. {
                Color::rgb(42, 48, 64)
            } else {
                Color::rgb(26, 30, 40)
            };
            let base = axis * k * step;
            line(
                r,
                c.world_to_screen(base + bounds.min * perpendicular),
                c.world_to_screen(base + bounds.max * perpendicular),
                if k == 0. { 2. } else { 1. },
                col,
            );
        }
    }
}

impl Sandbox {
    pub fn draw_view(&self, r: &mut Renderer2D, c: Camera2D, ids: &[usize], preview: bool) {
        r.camera(c);
        r.clear(if preview {
            Color::rgb(23, 28, 40)
        } else {
            Color::rgb(13, 15, 20)
        });
        if self.grid && !preview {
            grid(r, c);
        }
        for &id in ids {
            let obj = &self.world.objects[id];
            let Some(m) = self.world.nodes.world(id) else {
                continue;
            };
            r.world_rect(m, obj.size, obj.color);
            if preview {
                continue;
            }
            let selected = self.selected == Some(id);
            let hover = self.hover == Some(id);
            if self.boxes || selected || hover {
                let p = corners(Vec2::ZERO, obj.size).map(|p| m.transform_point2(p));
                if self.boxes {
                    let a = Aabb::from_points(p);
                    outline(
                        r,
                        corners(a.min, a.max).map(|v| c.world_to_screen(v)),
                        1.,
                        MARK,
                    );
                }
                outline(
                    r,
                    p.map(|v| c.world_to_screen(v)),
                    if selected { 4. } else { 2. },
                    if selected {
                        MARK
                    } else if hover {
                        WHITE
                    } else {
                        CYAN
                    },
                );
            }
            if self.pivots
                && let Some(pose) = self.world.nodes.pose(id)
            {
                let at = |p| c.world_to_screen(m.transform_point2(pose.pivot + p));
                let p = at(Vec2::ZERO);
                line(r, p, at(Vec2::X * 26.), 2., X);
                line(r, p, at(Vec2::Y * 26.), 2., Y);
                r.draw_rect(Rect::new(p.x - 3., p.y - 3., 6., 6.), MARK);
            }
        }
        if preview {
            outline(
                r,
                corners(Vec2::ZERO, self.camera.size())
                    .map(|p| c.world_to_screen(self.camera.screen_to_world(p))),
                1.5,
                CYAN,
            );
            outline(r, corners(Vec2::ONE, c.size() - Vec2::ONE), 2., VIOLET);
        }
    }
}
