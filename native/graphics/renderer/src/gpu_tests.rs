//! Opt-in pixel readback through the same pipeline as the window.
use crate::{Color, Pipeline, Rect, Renderer2D, Transform2D};
use glam::Vec2;
use std::time::Duration;

#[test]
fn shared_device_targets() -> Result<(), Box<dyn std::error::Error>> {
    let mut gpu = pollster::block_on(crate::GraphicsContext::headless())?;
    let mut scene = Renderer2D::default();
    assert!(gpu.target(0, 20).is_err());
    let a = gpu.target(64, 64)?;
    let b = gpu.target(128, 96)?;
    for t in [&a, &b, &a] {
        let mut c = crate::Camera2D::default();
        c.resize(Vec2::new(
            t.texture().width() as f32,
            t.texture().height() as f32,
        ));
        scene.begin_frame();
        scene.camera(c);
        scene.world_rect(glam::Affine2::IDENTITY, Vec2::splat(10.), Color::WHITE);
        gpu.render_to(&scene, t)?;
    }
    Ok(())
}

#[test]
fn offscreen_pixels() -> Result<(), Box<dyn std::error::Error>> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let info = adapter.get_info();
    println!("{} {:?}", info.name, info.backend);
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    // 64 RGBA pixels per row give the required 256-byte alignment without padding.
    let size = wgpu::Extent3d {
        width: 64,
        height: 64,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        format,
        dimension: wgpu::TextureDimension::D2,
        sample_count: 1,
        mip_level_count: 1,
        view_formats: &[],
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        texture_binding_view_dimension: None,
    });
    let pixels = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 64 * 256,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut scene = Renderer2D::default();
    scene.clear(Color::rgb(16, 16, 20));
    scene.draw_rect(Rect::new(0., 0., 16., 16.), Color::WHITE);
    scene.draw_rect(Rect::new(8., 8., 8., 8.), Color::rgba(0, 0, 0, 128));
    scene.draw_triangle(
        [Vec2::new(32., 0.), Vec2::new(64., 0.), Vec2::new(32., 32.)],
        Color::rgb(34, 211, 238),
    );
    scene.draw_transformed(
        Rect::new(4., 44., 24., 8.),
        Transform2D {
            rotation: std::f32::consts::FRAC_PI_2,
            ..Default::default()
        },
        Color::rgb(139, 92, 246),
    );

    let mut pipeline = Pipeline::new(&device, &queue, format);
    let mut camera = crate::Camera2D::default();
    camera.resize(Vec2::splat(64.));
    scene.camera(camera);
    let tex =
        pipeline
            .textures
            .create(&crate::texture::Pixels::rgba(1, 1, vec![255, 0, 0, 255])?)?;
    let mut sprite = crate::sprite::Sprite::new(tex);
    sprite.size = Vec2::splat(12.);
    sprite.transform.translation = Vec2::splat(10.);
    scene.sprites(&mut [sprite], true)?;
    pipeline.resize(&queue, size.width, size.height);
    let count = pipeline.upload(&device, &queue, &scene)?;
    let mut encoder = device.create_command_encoder(&Default::default());
    pipeline.encode(
        &mut encoder,
        &texture.create_view(&Default::default()),
        scene.background,
        count,
    );
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &pixels,
            layout: wgpu::TexelCopyBufferLayout {
                bytes_per_row: Some(256),
                ..Default::default()
            },
        },
        size,
    );
    let submission = queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    pixels.map_async(wgpu::MapMode::Read, .., move |result| {
        tx.send(result).unwrap()
    });
    device.poll(wgpu::PollType::Wait {
        submission_index: submission,
        timeout: Some(Duration::from_secs(10)),
    })?;
    rx.recv_timeout(Duration::from_secs(1))??;
    let data = pixels.slice(..).get_mapped_range()?;
    for (x, y, expected) in [
        (49, 49, [255, 0, 0, 255]),
        (2, 2, [255, 255, 255, 255]),
        (12, 12, [187, 187, 187, 255]), // Half black over white in linear light.
        (36, 4, [34, 211, 238, 255]),
        (16, 39, [139, 92, 246, 255]),
        (5, 48, [16, 16, 20, 255]),
    ] {
        let start = 256 * y + 4 * x;
        let actual = &data[start..start + 4];
        assert!(
            actual
                .iter()
                .zip(expected)
                .all(|(&a, b)| a.abs_diff(b) <= 1),
            "({x},{y}) got {actual:?}, expected {expected:?}"
        );
    }
    Ok(())
}

#[test]
fn lifetime() -> Result<(), Box<dyn std::error::Error>> {
    let mut gpu = pollster::block_on(crate::GraphicsContext::headless())?;
    let m = gpu.textures();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples/sprite_sandbox/assets/hero.png");
    let h = m.load(&path)?;
    assert_eq!(h, m.load(&path)?);
    assert_eq!(m.metadata(h).unwrap().size, [48, 48]);
    assert_eq!(m.usage().0, 5);
    assert!(!m.release(m.missing()));
    assert!(m.release(h));
    assert!(!m.release(h));
    assert_ne!(h, m.load(path)?);
    assert!(m.metadata(h).is_none());
    Ok(())
}
