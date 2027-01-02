//! Device-independent 2D batch in physical screen pixels.
use glam::{Mat2, Vec2};

/// Straight-alpha color with 8-bit sRGB channels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Color([u8; 4]);

impl Color {
    /// Opaque white.
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    /// Opaque color.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::rgba(r, g, b, 255)
    }

    /// An alpha of 0 is transparent and 255 is opaque.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self([r, g, b, a])
    }

    /// Parse RRGGBB or RRGGBBAA, optionally prefixed by #.
    pub fn from_hex(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#').unwrap_or(text);
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let value = u32::from_str_radix(hex, 16).ok()?;
        match hex.len() {
            6 => Some(Self(((value << 8) | 255).to_be_bytes())),
            8 => Some(Self(value.to_be_bytes())),
            _ => None,
        }
    }

    /// Convert sRGB to linear light; alpha is already linear.
    pub fn linear(self) -> [f32; 4] {
        fn channel(byte: u8) -> f32 {
            let x = f32::from(byte) / 255.0;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        }
        let [r, g, b, a] = self.0;
        [channel(r), channel(g), channel(b), f32::from(a) / 255.0]
    }
}

/// Rectangle measured from its top left corner.
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    /// Upper left corner, in pixels.
    pub position: Vec2,
    /// Width and height, in pixels.
    pub size: Vec2,
}

impl Rect {
    /// Construct a rectangle from x, y, width and height in pixels.
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            position: Vec2::new(x, y),
            size: Vec2::new(width, height),
        }
    }

    /// Top left, top right, bottom right and bottom left after transforming.
    pub fn corners(self, transform: Transform2D) -> [Vec2; 4] {
        let half = self.size * 0.5;
        let center = self.position + half + transform.translation;
        let rotation = Mat2::from_angle(transform.rotation);
        let extent = half * transform.scale;
        let x = rotation.x_axis * extent.x;
        let y = rotation.y_axis * extent.y;
        [
            center - x - y,
            center + x - y,
            center + x + y,
            center - x + y,
        ]
    }
}

/// Center-relative scaling and rotation followed by screen-space translation.
#[derive(Clone, Copy, Debug)]
pub struct Transform2D {
    /// Offset in pixels.
    pub translation: Vec2,
    /// Clockwise angle in radians.
    pub rotation: f32,
    /// Independent horizontal and vertical multipliers.
    pub scale: Vec2,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self {
            translation: Vec2::ZERO,
            rotation: 0.,
            scale: Vec2::ONE,
        }
    }
}
impl Transform2D {
    /// Local pivot in pixels. Translation gives its position in parent space.
    pub fn with_pivot(self, pivot: Vec2) -> crate::Pose {
        crate::Pose {
            position: self.translation,
            rotation: self.rotation,
            scale: self.scale,
            pivot,
        }
    }
}

/// Vertex layout consumed by the WGSL shader.
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct Vertex2D {
    /// Screen position in pixels.
    pub position: [f32; 2],
    /// Straight RGBA in linear light.
    pub color: [f32; 4],
    /// Select world projection instead of physical pixels.
    pub world: u32,
    pub uv: [f32; 2],
}

/// Ordered CPU batch. Keep it across frames to reuse its allocations.
pub struct Renderer2D {
    pub(crate) camera: Option<crate::Camera2D>,
    pub(crate) background: Color,
    pub(crate) vertices: Vec<Vertex2D>,
    pub(crate) indices: Vec<u32>,
    pub(crate) commands: crate::sprite::Commands,
    objects: usize,
}

impl Default for Renderer2D {
    fn default() -> Self {
        Self {
            camera: None,
            background: Color::rgb(22, 31, 46),
            vertices: Vec::new(),
            indices: Vec::new(),
            commands: Default::default(),
            objects: 0,
        }
    }
}

impl Renderer2D {
    /// Reset primitive data, retaining the chosen clear color.
    pub fn begin_frame(&mut self) {
        self.camera = None;
        self.vertices.clear();
        self.indices.clear();
        self.objects = 0;
        self.commands.clear();
    }

    /// Select the background color of the pass.
    pub fn clear(&mut self, color: Color) {
        self.background = color;
    }

    /// Number of submitted primitives, excluding the clear operation.
    pub fn object_count(&self) -> usize {
        self.objects
    }

    /// Project world vertices in this batch with the supplied camera.
    pub fn camera(&mut self, camera: crate::Camera2D) {
        self.camera = Some(camera);
    }
    /// Number of submitted triangles.
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }
    /// Append a local rectangle using a full world transform, including shear.
    pub fn world_rect(&mut self, m: glam::Affine2, size: Vec2, color: Color) {
        let start = self.vertices.len();
        self.append(
            crate::space::corners(size).map(|p| m.transform_point2(p)),
            color,
            &[0, 1, 2, 0, 2, 3],
        );
        for v in &mut self.vertices[start..] {
            v.world = 1;
        }
    }

    /// Append an axis-aligned rectangle.
    pub fn draw_rect(&mut self, rect: Rect, color: Color) {
        self.draw_transformed(rect, Transform2D::default(), color);
    }

    /// Append a filled rectangle transformed about its center.
    pub fn draw_transformed(&mut self, rect: Rect, transform: Transform2D, color: Color) {
        self.append(rect.corners(transform), color, &[0, 1, 2, 0, 2, 3]);
    }

    /// Append a filled triangle in screen coordinates.
    pub fn draw_triangle(&mut self, points: [Vec2; 3], color: Color) {
        self.append(points, color, &[0, 1, 2]);
    }

    fn append<const N: usize>(&mut self, points: [Vec2; N], color: Color, indices: &[u32]) {
        self.append_textured(points, color, indices, None)
    }
    pub(crate) fn append_textured<const N: usize>(
        &mut self,
        points: [Vec2; N],
        color: Color,
        indices: &[u32],
        key: Option<(crate::texture::TextureHandle, crate::texture::Sampling)>,
    ) {
        self.commands
            .push(key, self.indices.len(), self.indices.len() + indices.len());
        let base = self.vertices.len() as u32;
        let color = color.linear();
        self.vertices.extend(points.map(|v| Vertex2D {
            world: 0,
            uv: [0.; 2],
            position: v.to_array(),
            color,
        }));
        self.indices.extend(indices.iter().map(|&i| base + i));
        self.objects += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hex_and_alpha() {
        assert_eq!(Color::from_hex("#8B5CF6"), Some(Color::rgb(139, 92, 246)));
        assert_eq!(
            Color::from_hex("22D3EE80"),
            Some(Color::rgba(34, 211, 238, 128))
        );
        for bad in ["red", "+12345", "ёжик", "#FFFF", "##000000"] {
            assert_eq!(Color::from_hex(bad), None);
        }
        let [r, g, b, a] = Color::rgba(0, 128, 255, 128).linear();
        assert_eq!([r, b, a], [0.0, 1.0, 128. / 255.]);
        assert!((g - 0.21586).abs() < 0.00001);
    }
    #[test]
    fn center_scale_rotate_translate() {
        let rect = Rect::new(0., 0., 6., 4.);
        assert_eq!(rect.corners(Transform2D::default())[2], rect.size);
        let corners = rect.corners(Transform2D {
            rotation: std::f32::consts::FRAC_PI_2,
            scale: Vec2::new(2., 0.5),
            translation: Vec2::new(5., 8.),
        });
        assert!(corners[0].abs_diff_eq(Vec2::new(9., 4.), 0.0001));
        assert!(corners[2].abs_diff_eq(Vec2::new(7., 16.), 0.0001));
    }
    #[test]
    fn ordered_indices_and_frame_reset() {
        let mut scene = Renderer2D::default();
        scene.draw_triangle([Vec2::ZERO, Vec2::X, Vec2::Y], Color::WHITE);
        scene.draw_rect(Rect::new(3., 4., 5., 6.), Color::WHITE);
        assert_eq!(scene.indices, [0, 1, 2, 3, 4, 5, 3, 5, 6]);
        assert_eq!(scene.object_count(), 2);
        let capacity = scene.vertices.capacity();
        scene.begin_frame();
        assert_eq!(scene.vertices.capacity(), capacity);
        assert_eq!(scene.object_count(), 0);
        assert!(scene.indices.is_empty() && scene.vertices.is_empty());
    }
}
