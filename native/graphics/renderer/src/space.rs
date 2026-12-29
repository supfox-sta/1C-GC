use glam::{Affine2, Mat4, Vec2, vec2};
use serde::{Deserialize, Serialize};

/// Persistent local transform. Position denotes the pivot in parent space.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Pose {
    pub position: Vec2,
    pub rotation: f32,
    pub scale: Vec2,
    pub pivot: Vec2,
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            position: Vec2::ZERO,
            rotation: 0.,
            scale: Vec2::ONE,
            pivot: Vec2::ZERO,
        }
    }
}
impl Pose {
    /// Scale about the pivot, rotate clockwise and translate.
    pub fn local(self) -> Affine2 {
        Affine2::from_scale_angle_translation(self.scale, self.rotation, self.position)
            * Affine2::from_translation(-self.pivot)
    }
    /// Set rotation from degrees.
    pub fn degrees(mut self, angle: f32) -> Self {
        self.rotation = angle.to_radians();
        self
    }
}

/// Return no inverse for collapsed axes or non-finite results.
pub fn inverse(m: Affine2) -> Option<Affine2> {
    let d = m.matrix2.determinant();
    if !d.is_finite() || d == 0. {
        return None;
    }
    let inv = m.inverse();
    inv.is_finite().then_some(inv)
}

/// Orthographic camera operating in physical pixels.
#[derive(Clone, Copy, Debug)]
pub struct Camera2D {
    position: Vec2,
    rotation: f32,
    zoom: f32,
    size: Vec2,
}
impl Default for Camera2D {
    fn default() -> Self {
        Self {
            position: Vec2::ZERO,
            rotation: 0.,
            zoom: 1.,
            size: Vec2::ONE,
        }
    }
}
impl Camera2D {
    /// Supported positive zoom range.
    pub const ZOOM_RANGE: std::ops::RangeInclusive<f32> = 0.05..=12.;
    /// Physical viewport extent.
    pub fn size(self) -> Vec2 {
        self.size
    }
    /// Optical center.
    pub fn position(self) -> Vec2 {
        self.position
    }
    /// Pixels per world unit.
    pub fn zoom(self) -> f32 {
        self.zoom
    }
    /// Angle in radians.
    pub fn rotation(self) -> f32 {
        self.rotation
    }
    /// Minimized windows retain their last valid viewport.
    pub fn resize(&mut self, size: Vec2) {
        if size.is_finite() && size.min_element() >= 1. {
            self.size = size;
        }
    }
    /// Pan by a world displacement.
    pub fn translate(&mut self, delta: Vec2) {
        let next = self.position + delta;
        if next.is_finite() && next.abs().max_element() < f32::MAX / 64. {
            self.position = next;
        }
    }
    /// Rotate clockwise in radians.
    pub fn rotate(&mut self, r: f32) {
        if r.is_finite() {
            self.rotation = (self.rotation + r).rem_euclid(std::f32::consts::TAU);
        }
    }
    /// Clamp finite zoom, ignoring invalid input.
    pub fn set_zoom(&mut self, z: f32) {
        if z.is_finite() {
            self.zoom = z.clamp(*Self::ZOOM_RANGE.start(), *Self::ZOOM_RANGE.end());
        }
    }
    /// Change zoom while preserving the point under a physical cursor.
    pub fn zoom_at_cursor(&mut self, z: f32, cursor: Vec2) {
        let anchor = self.screen_to_world(cursor);
        self.set_zoom(z);
        self.translate(anchor - self.screen_to_world(cursor));
    }
    /// World to centered view.
    pub fn view_matrix(self) -> Affine2 {
        Affine2::from_scale_angle_translation(Vec2::splat(self.zoom), -self.rotation, Vec2::ZERO)
            * Affine2::from_translation(-self.position)
    }
    /// View to clip space.
    pub fn projection_matrix(self) -> Mat4 {
        Mat4::from_scale((vec2(2., -2.) / self.size).extend(1.))
    }
    /// World to clip space for the WGSL uniform.
    pub fn view_projection_matrix(self) -> Mat4 {
        let view = self.view_matrix();
        self.projection_matrix()
            * Mat4::from_cols(
                view.matrix2.x_axis.extend(0.).extend(0.),
                view.matrix2.y_axis.extend(0.).extend(0.),
                glam::Vec4::Z,
                view.translation.extend(0.).extend(1.),
            )
    }
    /// World point to physical client pixels.
    pub fn world_to_screen(self, p: Vec2) -> Vec2 {
        self.view_matrix().transform_point2(p) + self.size * 0.5
    }
    /// Physical client pixels to world point.
    pub fn screen_to_world(self, p: Vec2) -> Vec2 {
        self.position + Vec2::from_angle(self.rotation).rotate((p - self.size * 0.5) / self.zoom)
    }
    /// Axis-aligned extent of the rotated viewport in world units.
    pub fn bounds(self) -> Aabb {
        Aabb::from_points(corners(self.size).map(|p| self.screen_to_world(p)))
    }
}

/// Corners of a local rectangle.
pub(crate) fn corners(size: Vec2) -> [Vec2; 4] {
    [Vec2::ZERO, vec2(size.x, 0.), size, vec2(0., size.y)]
}

/// Inclusive bounds used for broad-phase picking and conservative culling.
#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: Vec2,
    pub max: Vec2,
}
impl Aabb {
    /// Enclose four transformed corners.
    pub fn from_points(p: [Vec2; 4]) -> Self {
        Self {
            min: p.into_iter().fold(p[0], Vec2::min),
            max: p.into_iter().fold(p[0], Vec2::max),
        }
    }
    /// Transform a local rectangle.
    pub fn rect(m: Affine2, size: Vec2) -> Self {
        Self::from_points(corners(size).map(|p| m.transform_point2(p)))
    }
    /// Include touching edges.
    pub fn intersects(self, other: Self) -> bool {
        self.max.cmpge(other.min).all() && other.max.cmpge(self.min).all()
    }
}

struct Node {
    pose: Pose,
    parent: Option<usize>,
    children: Vec<usize>,
    world: Affine2,
}
/// Stable slots within one world. Deleted slots are never recycled.
#[derive(Default)]
pub struct Hierarchy(Vec<Option<Node>>);
impl Hierarchy {
    fn node(&self, id: usize) -> Option<&Node> {
        self.0.get(id)?.as_ref()
    }
    /// Append a root.
    pub fn add(&mut self, pose: Pose) -> usize {
        let id = self.0.len();
        self.0.push(Some(Node {
            pose,
            parent: None,
            children: vec![],
            world: pose.local(),
        }));
        id
    }
    /// Retrieve serializable data.
    pub fn pose(&self, id: usize) -> Option<Pose> {
        Some(self.node(id)?.pose)
    }
    /// Parent slot, if attached.
    pub fn parent(&self, id: usize) -> Option<usize> {
        self.node(id)?.parent
    }
    /// Children in insertion order.
    pub fn children(&self, id: usize) -> Option<&[usize]> {
        Some(&self.node(id)?.children)
    }
    /// Cached world transform including shear.
    pub fn world(&self, id: usize) -> Option<Affine2> {
        Some(self.node(id)?.world)
    }
    /// Recompute the changed subtree iteratively.
    pub fn set(&mut self, id: usize, pose: Pose) -> bool {
        let Some(Some(node)) = self.0.get_mut(id) else {
            return false;
        };
        node.pose = pose;
        let mut pending = Vec::new();
        let mut current = Some(id);
        while let Some(i) = current {
            let parent = self
                .parent(i)
                .and_then(|p| self.world(p))
                .unwrap_or(Affine2::IDENTITY);
            if let Some(n) = &mut self.0[i] {
                n.world = parent * n.pose.local();
                pending.extend(n.children.iter().copied());
            }
            current = pending.pop();
        }
        true
    }
    /// Preserve local pose. Reject invalid parents and cycles before mutation.
    pub fn reparent(&mut self, id: usize, parent: Option<usize>) -> bool {
        let Some(pose) = self.pose(id) else {
            return false;
        };
        let mut cursor = parent;
        while let Some(p) = cursor {
            if p == id || self.node(p).is_none() {
                return false;
            }
            cursor = self.parent(p);
        }
        if let Some(p) = self.parent(id)
            && let Some(n) = &mut self.0[p]
        {
            n.children.retain(|&c| c != id);
        }
        if let Some(p) = parent
            && let Some(n) = &mut self.0[p]
        {
            n.children.push(id);
        }
        if let Some(n) = &mut self.0[id] {
            n.parent = parent;
        }
        self.set(id, pose)
    }
    /// Detach children as roots and invalidate the slot.
    pub fn remove(&mut self, id: usize) -> bool {
        if !self.reparent(id, None) {
            return false;
        }
        if let Some(n) = self.0[id].take() {
            for child in n.children {
                self.reparent(child, None);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pivot_rotation_inverse() {
        let m = Pose {
            position: vec2(8., 4.),
            pivot: Vec2::ONE,
            scale: vec2(-2., 3.),
            ..Default::default()
        }
        .degrees(90.)
        .local();
        let p = vec2(2., 1.);
        assert!(m.transform_point2(p).abs_diff_eq(vec2(8., 2.), 1e-5));
        assert!(
            inverse(m)
                .unwrap()
                .transform_point2(m.transform_point2(p))
                .abs_diff_eq(p, 1e-5)
        );
        assert!(inverse(Affine2::from_scale(Vec2::ZERO)).is_none());
    }
    #[test]
    fn camera_roundtrip() {
        let mut c = Camera2D::default();
        c.resize(vec2(1024., 720.));
        c.translate(vec2(31., -80.));
        c.rotate(0.7);
        let cursor = vec2(45., 110.);
        let p = c.screen_to_world(cursor);
        c.zoom_at_cursor(2.5, cursor);
        assert!(c.world_to_screen(p).abs_diff_eq(cursor, 0.001));
        let clip = c.view_projection_matrix().transform_point3(p.extend(0.));
        assert!(
            clip.truncate()
                .abs_diff_eq(cursor * vec2(2., -2.) / c.size() + vec2(-1., 1.), 1e-5)
        );
        c.resize(Vec2::ZERO);
        c.set_zoom(f32::NAN);
        assert_eq!(c.zoom(), 2.5);
        c.resize(vec2(400., 200.));
        assert!(
            c.world_to_screen(c.position())
                .abs_diff_eq(vec2(200., 100.), 0.001)
        );
    }
    #[test]
    fn hierarchy() {
        let mut h = Hierarchy::default();
        let a = h.add(Pose::default());
        let b = h.add(Pose {
            position: Vec2::X,
            ..Default::default()
        });
        assert!(h.reparent(b, Some(a)));
        assert!(!h.reparent(a, Some(b)));
        assert!(!h.reparent(a, Some(a)));
        h.set(
            a,
            Pose {
                scale: vec2(3., 1.),
                ..Default::default()
            }
            .degrees(90.),
        );
        assert!(
            h.world(b)
                .unwrap()
                .translation
                .abs_diff_eq(vec2(0., 3.), 1e-5)
        );
        assert!(h.remove(a));
        assert!(h.world(a).is_none());
        assert_eq!(h.world(b).unwrap().translation, Vec2::X);
        assert!(!h.reparent(b, Some(a)));
    }
    #[test]
    fn culling() {
        let mut c = Camera2D::default();
        c.resize(Vec2::splat(100.));
        c.rotate(0.4);
        c.set_zoom(2.);
        let bounds = c.bounds();
        assert!(bounds.intersects(Aabb::rect(
            Affine2::from_translation(vec2(-36., 0.)),
            Vec2::splat(15.)
        )));
        assert!(!bounds.intersects(Aabb::rect(
            Affine2::from_translation(vec2(100., 0.)),
            Vec2::ONE
        )));
    }
}
