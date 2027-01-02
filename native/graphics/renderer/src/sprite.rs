use crate::{
    Aabb, Color, Renderer2D, Transform2D,
    texture::{Sampling, TextureHandle},
};
use glam::Vec2;
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
impl Region {
    pub fn uv(self, [w, h]: [u32; 2], flip: [bool; 2]) -> Option<[[f32; 2]; 4]> {
        let Self {
            x,
            y,
            width,
            height,
        } = self;
        if width == 0 || height == 0 || x.checked_add(width)? > w || y.checked_add(height)? > h {
            return None;
        }
        let (mut l, mut r) = (x as f32 / w as f32, (x + width) as f32 / w as f32);
        let (mut t, mut b) = (y as f32 / h as f32, (y + height) as f32 / h as f32);
        if flip[0] {
            std::mem::swap(&mut l, &mut r)
        }
        if flip[1] {
            std::mem::swap(&mut t, &mut b)
        }
        Some([[l, t], [r, t], [r, b], [l, b]])
    }
}
#[derive(Deserialize)]
pub struct Atlas {
    pub texture: String,
    regions: BTreeMap<String, Region>,
}
impl Atlas {
    pub fn json(data: &str, size: [u32; 2]) -> Result<Self, Box<dyn std::error::Error>> {
        let atlas: Self = serde_json::from_str(data)?;
        if atlas
            .regions
            .values()
            .any(|r| r.uv(size, [false; 2]).is_none())
        {
            return Err("Invalid atlas region".into());
        }
        Ok(atlas)
    }
    pub fn named(&self, name: &str) -> Option<Region> {
        self.regions.get(name).copied()
    }
    pub fn grid([w, h]: [u32; 2], [width, height]: [u32; 2], index: u32) -> Option<Region> {
        let n = w.checked_div(width)?;
        let row = index.checked_div(n)?;
        if row >= h.checked_div(height)? {
            return None;
        }
        Some(Region {
            x: index % n * width,
            y: row * height,
            width,
            height,
        })
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Sprite {
    pub texture: TextureHandle,
    pub sampling: Sampling,
    pub transform: Transform2D,
    pub size: Vec2,
    pub pivot: Vec2,
    pub tint: Color,
    pub source: Option<Region>,
    pub flip: [bool; 2],
    pub layer: i32,
    pub order: i32,
}
impl Sprite {
    pub fn new(texture: TextureHandle) -> Self {
        Self {
            texture,
            size: Vec2::from_array(texture.size().map(|x| x as f32)),
            sampling: Sampling::default(),
            transform: Transform2D::default(),
            pivot: Vec2::ZERO,
            tint: Color::WHITE,
            source: None,
            flip: [false; 2],
            layer: 0,
            order: 0,
        }
    }
}
#[derive(Default, Debug, Clone, Copy)]
pub struct SpriteStats {
    pub submitted: usize,
    pub rendered: usize,
    pub culled: usize,
    pub batches: usize,
    pub switches: usize,
    pub textures: usize,
    pub upload_bytes: usize,
}
#[derive(Default)]
pub(crate) struct Commands {
    pub runs: Vec<Run>,
    seen: HashSet<TextureHandle>,
    stats: SpriteStats,
}
pub(crate) struct Run {
    pub key: Option<(TextureHandle, Sampling)>,
    pub indices: std::ops::Range<u32>,
}
impl Commands {
    pub fn clear(&mut self) {
        self.runs.clear();
        self.seen.clear();
        self.stats = SpriteStats::default()
    }
    pub fn push(&mut self, key: Option<(TextureHandle, Sampling)>, start: usize, end: usize) {
        if let Some(last) = self.runs.last_mut()
            && last.key == key
        {
            last.indices.end = end as u32;
            return;
        }
        if let Some((h, _)) = key {
            if self
                .runs
                .last()
                .is_some_and(|r| r.key.map(|k| k.0) != Some(h))
            {
                self.stats.switches += 1
            }
            self.seen.insert(h);
            self.stats.batches += 1;
        }
        self.runs.push(Run {
            key,
            indices: start as u32..end as u32,
        })
    }
}
impl Renderer2D {
    pub fn draw_calls(&self) -> usize {
        self.commands.runs.len()
    }
    pub fn sprite_stats(&self) -> SpriteStats {
        SpriteStats {
            textures: self.commands.seen.len(),
            upload_bytes: self.vertices.len() * size_of::<crate::Vertex2D>()
                + self.indices.len() * 4
                + 16
                + 64 * usize::from(self.camera.is_some()),
            ..self.commands.stats
        }
    }
    /// Stable painter order within this submission. Requires a world camera.
    pub fn sprites(&mut self, sprites: &mut [Sprite], cull: bool) -> Result<(), &'static str> {
        let bounds = self.camera.ok_or("Missing camera")?.bounds();
        sprites.sort_by_key(|s| (s.layer, s.order));
        for s in sprites {
            self.commands.stats.submitted += 1;
            let m = s.transform.with_pivot(s.pivot).local();
            if cull && !bounds.intersects(Aabb::rect(m, s.size)) {
                self.commands.stats.culled += 1;
                continue;
            }
            let [width, height] = s.texture.size();
            let uv = s
                .source
                .unwrap_or(Region {
                    x: 0,
                    y: 0,
                    width,
                    height,
                })
                .uv([width, height], s.flip)
                .ok_or("Invalid source rectangle")?;
            let start = self.vertices.len();
            self.append_textured(
                crate::space::corners(s.size).map(|p| m.transform_point2(p)),
                s.tint,
                &[0, 1, 2, 0, 2, 3],
                Some((s.texture, s.sampling)),
            );
            for (v, uv) in self.vertices[start..].iter_mut().zip(uv) {
                v.world = 1;
                v.uv = uv
            }
            self.commands.stats.rendered += 1;
        }
        Ok(())
    }
}
#[test]
fn atlas_uv() {
    let r = Atlas::grid([8, 4], [4, 4], 1).unwrap();
    assert_eq!(r.uv([8, 4], [true, true]).unwrap()[0], [1., 1.]);
    assert!(Atlas::grid([8, 4], [4, 4], 2).is_none());
    let json = r#"{"texture":"a","regions":{"a":{"x":4,"y":0,"width":4,"height":4}}}"#;
    assert_eq!(Atlas::json(json, [8, 4]).unwrap().named("a"), Some(r));
    assert!(Atlas::json(json, [7, 4]).is_err())
}
#[test]
fn ordering() {
    let mut a = Sprite::new(TextureHandle {
        id: 1,
        size: [4, 4],
    });
    a.tint = Color::rgba(255, 0, 0, 128);
    let mut b = a;
    b.texture.id = 2;
    b.order = 1;
    let mut c = a;
    c.order = 2;
    let mut far = a;
    far.transform.translation = Vec2::splat(1e6);
    let mut scene = Renderer2D::default();
    scene.camera(Default::default());
    scene.sprites(&mut [c, b, a, a, far], true).unwrap();
    let s = scene.sprite_stats();
    assert_eq!((s.submitted, s.culled, s.batches, s.switches), (5, 1, 3, 2));
    assert_eq!(scene.vertices[0].color, a.tint.linear());
}
