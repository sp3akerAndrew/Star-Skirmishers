//! Shows the canvas with Bevy, as one mesh with one texture.
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::camera::{CompositingSpace, Hdr, ScalingMode};
use bevy::image::ImageSampler;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use game::canvas::{Canvas, Point, ATLAS, HEIGHT, UV, WIDTH};
use std::sync::OnceLock;

/// Bevy blends in the color space of the screen (`CompositingSpace::Srgb`), but takes linear colors.
fn linear([r, g, b, a]: [u8; 4]) -> [f32; 4] {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        std::array::from_fn(|i| {
            let v = i as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        })
    });
    [table[r as usize], table[g as usize], table[b as usize], f32::from(a) / 255.0]
}

fn mesh(points: &[Point], indices: &[u32]) -> Mesh {
    const TEXTURE: f32 = UV as f32 * ATLAS as f32;
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    let middle = [WIDTH as f32 / 2.0, HEIGHT as f32 / 2.0];
    let positions: Vec<_> = points.iter().map(|p| [p.at[0] - middle[0], middle[1] - p.at[1], 0.0]).collect();
    let uvs: Vec<_> = points.iter().map(|p| p.uv.map(|k| f32::from(k) / TEXTURE)).collect();
    let colors: Vec<_> = points.iter().map(|p| linear(p.ink)).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices.to_vec()));
    mesh
}
fn texture(canvas: &Canvas) -> Image {
    let size = Extent3d { width: ATLAS as u32, height: ATLAS as u32, depth_or_array_layers: 1 };
    let format = TextureFormat::Rgba8UnormSrgb;
    let mut im = Image::new(size, TextureDimension::D2, canvas.texture().to_vec(), format, RenderAssetUsages::RENDER_WORLD);
    im.sampler = ImageSampler::nearest();
    im
}

/// The mesh that shows the canvas.
///
/// The second mesh is one invisible triangle that never changes. Bevy keeps all meshes in shared buffers and throws a
/// buffer away when its last mesh goes. Without this one, that would happen for every picture, which cost more than
/// everything else together.
#[derive(Resource)]
pub struct Screen(Handle<Mesh>, #[allow(dead_code)] Handle<Mesh>);

pub fn set_up(canvas: &Canvas, commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<ColorMaterial>, images: &mut Assets<Image>) {
    let nothing = || mesh(&[Point::default(); 3], &[0, 0, 0]);
    let shown = meshes.add(nothing());
    let texture = Some(images.add(texture(canvas)));
    commands.spawn((Mesh2d(shown.clone()), MeshMaterial2d(materials.add(ColorMaterial { texture, ..default() })), NoFrustumCulling));
    // `Srgb` blends like a browser's canvas. In a browser that needs a surface that WebGL offers only with more bits per
    // color (`Hdr`), which costs more and a second pass over the whole picture.
    let mut camera = commands.spawn((Camera2d, CompositingSpace::Srgb, Msaa::Off, projection(1.0)));
    if cfg!(target_arch = "wasm32") || !crate::trim::on() {
        camera.insert(Hdr);
    }
    commands.insert_resource(Screen(shown, meshes.add(nothing())));
}
/// Shows the whole canvas in a window of any shape, like `game::canvas::points_per_pixel`.
pub fn projection(zoom: f64) -> Projection {
    let scaling_mode = ScalingMode::AutoMin { min_width: (WIDTH / zoom) as f32, min_height: (HEIGHT / zoom) as f32 };
    Projection::Orthographic(OrthographicProjection { scaling_mode, ..OrthographicProjection::default_2d() })
}
pub fn show(canvas: &Canvas, screen: &Screen, meshes: &mut Assets<Mesh>) {
    // An empty mesh cannot be drawn, but every screen has a background.
    if !canvas.indices.is_empty() {
        let _ = meshes.insert(&screen.0, mesh(&canvas.points, &canvas.indices));
    }
}
