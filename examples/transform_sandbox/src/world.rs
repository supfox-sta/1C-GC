use enterprise_renderer::{Aabb, Camera2D, Color, Hierarchy, Pose, inverse};
use glam::{Affine2, Vec2, vec2};

pub const VIOLET: Color = Color::rgb(139, 92, 246);
pub const CYAN: Color = Color::rgb(34, 211, 238);
pub const GREEN: Color = Color::rgb(52, 211, 153);
pub const WHITE: Color = Color::rgb(245, 245, 245);

pub struct Object {
    pub size: Vec2,
    pub color: Color,
    spin: f32,
}

/// Draw order is insertion order. Indices live only within this demo world.
#[derive(Default)]
pub struct World {
    pub nodes: Hierarchy,
    pub objects: Vec<Object>,
    pub player: usize,
}
impl World {
    fn add(&mut self, position: Vec2, size: Vec2, color: Color, spin: f32) -> usize {
        self.objects.push(Object { size, color, spin });
        self.nodes.add(Pose {
            position,
            pivot: size * 0.5,
            ..Default::default()
        })
    }
    pub fn new(count: usize, mut seed: u64) -> Self {
        let mut world = Self::default();
        let mut rand = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 40) as f32 / 16777216.
        };
        // Keep a clear central zone. The same seed preserves the background prefix.
        while world.objects.len() + 21 < count {
            let p = vec2(rand() - 0.5, rand() - 0.5) * vec2(3200., 2200.);
            if p.x.abs() < 525. && p.y.abs() < 310. {
                continue;
            }
            let i = world.add(
                p,
                vec2(12. + rand() * 44., 8. + rand() * 18.),
                [
                    Color::rgba(139, 92, 246, 150),
                    Color::rgba(34, 211, 238, 125),
                    Color::rgba(52, 211, 153, 145),
                ][(rand() * 3.) as usize],
                if rand() < 0.1 { rand() - 0.5 } else { 0. },
            );
            if let Some(mut pose) = world.nodes.pose(i) {
                pose.rotation = rand() * 3.;
                world.nodes.set(i, pose);
            }
        }
        for (center, color) in [
            (vec2(-365., -175.), CYAN),
            (vec2(360., -160.), VIOLET),
            (vec2(-360., 180.), GREEN),
            (vec2(365., 180.), CYAN),
        ] {
            for j in 0..4 {
                let i = world.add(
                    center + vec2(j as f32 * 32. - 48., 0.),
                    vec2(20., 72.),
                    color,
                    0.,
                );
                let mut pose = world.nodes.pose(i).expect("fresh object");
                pose.scale.y = 0.45 + j as f32 * 0.25;
                pose.rotation = 0.28;
                world.nodes.set(i, pose);
            }
        }
        let hub = world.add(vec2(190., 0.), Vec2::splat(56.), VIOLET, 0.65);
        for x in [-70., 70.] {
            let child = world.add(
                Vec2::splat(28.) + vec2(x, 0.),
                Vec2::splat(24.),
                GREEN,
                -1.2,
            );
            world.nodes.reparent(child, Some(hub));
        }
        let blade = world.add(
            vec2(-200., 0.),
            vec2(105., 32.),
            Color::rgba(139, 92, 246, 174),
            -0.8,
        );
        world.nodes.set(
            blade,
            Pose {
                position: vec2(-200., 0.),
                pivot: vec2(10., 16.),
                ..Default::default()
            },
        );
        world.player = world.add(Vec2::ZERO, Vec2::splat(48.), WHITE, 0.);
        world
    }
    pub fn update(&mut self, dt: f32, movement: Vec2) {
        for (i, obj) in self.objects.iter().enumerate() {
            if obj.spin == 0. && i != self.player {
                continue;
            }
            if let Some(mut pose) = self.nodes.pose(i) {
                pose.rotation = (pose.rotation + obj.spin * dt) % std::f32::consts::TAU;
                if i == self.player {
                    pose.position += movement;
                }
                self.nodes.set(i, pose);
            }
        }
    }
    pub fn visible(&self, camera: Camera2D, cull: bool, ids: &mut Vec<usize>) {
        ids.clear();
        let view = camera.view_matrix();
        let half = camera.size() * 0.5;
        let bounds = Aabb {
            min: -half,
            max: half,
        };
        for (id, o) in self.objects.iter().enumerate() {
            if let Some(m) = self.nodes.world(id)
                && (!cull || bounds.intersects(Aabb::rect(view * m, o.size)))
            {
                ids.push(id);
            }
        }
    }
    pub fn pick(&self, p: Vec2) -> Option<(usize, Vec2)> {
        self.objects.iter().enumerate().rev().find_map(|(id, o)| {
            let local = inverse(self.nodes.world(id)?)?.transform_point2(p);
            (local.cmpge(Vec2::ZERO).all() && local.cmple(o.size).all()).then_some((id, local))
        })
    }
    pub fn drag(&mut self, id: usize, anchor: Vec2, cursor: Vec2) {
        let Some(mut pose) = self.nodes.pose(id) else {
            return;
        };
        let parent = self
            .nodes
            .parent(id)
            .and_then(|p| self.nodes.world(p))
            .unwrap_or(Affine2::IDENTITY);
        if let Some(inv) = inverse(parent) {
            pose.position += inv.transform_point2(cursor) - pose.local().transform_point2(anchor);
            self.nodes.set(id, pose);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotated_scaled_picking() {
        let mut w = World::default();
        let i = w.add(Vec2::ZERO, vec2(40., 8.), WHITE, 0.);
        w.nodes.set(
            i,
            Pose {
                pivot: vec2(20., 4.),
                scale: vec2(2., 1.),
                ..Default::default()
            }
            .degrees(90.),
        );
        assert!(w.pick(vec2(10., 0.)).is_none());
        let (id, local) = w.pick(vec2(0., 35.)).unwrap();
        assert_eq!(id, i);
        w.drag(id, local, Vec2::ONE);
        assert!(
            w.nodes
                .world(i)
                .unwrap()
                .transform_point2(local)
                .abs_diff_eq(Vec2::ONE, 1e-4)
        );
        let j = w.add(Vec2::ONE, Vec2::splat(20.), GREEN, 0.);
        assert_eq!(w.pick(Vec2::ONE).unwrap().0, j);
    }
    #[test]
    fn independent_worlds() {
        let mut a = World::new(100, 42);
        let b = World::new(100, 42);
        assert_eq!(a.objects.len(), 100);
        assert_eq!(a.nodes.world(0), b.nodes.world(0));
        a.update(0.1, Vec2::X);
        assert_ne!(a.nodes.world(a.player), b.nodes.world(b.player));
        let mut ids = vec![];
        b.visible(Camera2D::default(), true, &mut ids);
        assert_eq!(ids, [b.player]);
        b.visible(Camera2D::default(), false, &mut ids);
        assert_eq!(ids.len(), 100);
    }
}
