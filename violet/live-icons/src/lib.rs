//! XDG lookup and animated glTF geometry for interactive, application-driven icons.
mod animation;
pub use animation::Rig;
use anyhow::{Context, Result, ensure};
use glam::{Mat4, Vec3};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

pub fn user_data() -> PathBuf {
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/share")
        })
}
pub fn data_dirs() -> Vec<PathBuf> {
    let dirs = env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::iter::once(user_data())
        .chain(env::split_paths(&dirs).filter(|p| p.is_absolute()))
        .collect()
}
fn valid(s: &str) -> bool {
    !s.is_empty() && s != "." && s != ".." && !s.contains('/')
}
pub fn destination(theme: &str, name: &str) -> Result<PathBuf> {
    ensure!(valid(theme) && valid(name), "expected theme and icon names");
    Ok(user_data().join(format!("icons/{theme}/scalable/apps/{name}.glb")))
}
pub fn find(theme: &str, names: &[&str]) -> Option<PathBuf> {
    resolve(&data_dirs(), theme, names)
}
fn resolve(dirs: &[PathBuf], theme: &str, names: &[&str]) -> Option<PathBuf> {
    for t in [theme, "hicolor"].into_iter().filter(|s| valid(s)) {
        for dir in dirs {
            for name in names.iter().filter(|s| valid(s)) {
                let p = dir.join(format!("icons/{t}/scalable/apps/{name}.glb"));
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub struct Mesh {
    pub vertices: Vec<[f32; 5]>,
    pub indices: Vec<u32>,
    pub texture: Option<image::RgbaImage>,
    pub color: [f32; 4],
}
pub struct Model {
    pub meshes: Vec<Mesh>,
    pub rig: Rig,
}
pub fn read(path: &Path) -> Result<Vec<Mesh>> {
    Ok(load(path)?.meshes)
}
pub fn load(path: &Path) -> Result<Model> {
    let mut rig = Rig::default();
    ensure!(
        fs::metadata(path)?.len() <= 32 * 1024 * 1024,
        "model exceeds 32 MiB"
    );
    let file = gltf::Gltf::open(path)?;
    let bin = file.blob.as_deref().context("expected binary GLB")?;
    ensure!(file.buffers().len()==1&&file.buffers().all(|b|matches!(b.source(),gltf::buffer::Source::Bin)&&b.length()<=bin.len()),"expected embedded buffer");
    let scene = file
        .default_scene()
        .or_else(|| file.scenes().next())
        .context("no scene")?;
    let mut stack: Vec<_> = scene.nodes().map(|n| (n, Mat4::IDENTITY, None)).collect();
    let mut parts = Vec::new();
    let mut seen = std::collections::HashMap::new();
    let mut total = 0;
    let mut pixels = 0;
    while let Some((node, parent, parent_index)) = stack.pop() {
        let index = seen.len();
        ensure!(
            seen.insert(node.index(), index).is_none() && seen.len() <= 4096,
            "invalid node tree"
        );
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        rig.node(&node, parent_index, world);
        stack.extend(node.children().map(|n| (n, world, Some(index))));
        let Some(mesh) = node.mesh() else { continue };
        for p in mesh.primitives() {
            ensure!(
                parts.len() < 128 && p.mode() == gltf::mesh::Mode::Triangles,
                "expected at most 128 triangle primitives"
            );
            let reader = p.reader(|_| Some(bin));
            let pos = reader.read_positions().context("missing positions")?;
            total += pos.len();
            ensure!(total <= 500000, "too many vertices");
            let mut vertices = Vec::with_capacity(pos.len());
            for v in pos {
                let v = world.transform_point3(Vec3::from(v));
                ensure!(v.is_finite(), "invalid coordinates");
                vertices.push([v.x, v.y, v.z, 0., 0.]);
            }
            let indices: Vec<u32> = match reader.read_indices() {
                Some(idx) => {
                    let iter = idx.into_u32();
                    ensure!(iter.len() <= 1_500_000, "too many indices");
                    iter.collect()
                }
                None => (0..vertices.len() as u32).collect(),
            };
            ensure!(
                indices.len().is_multiple_of(3)
                    && indices.iter().all(|&i| (i as usize) < vertices.len()),
                "invalid triangles"
            );
            let mat = p.material().pbr_metallic_roughness();
            let texture = if let Some(t) = mat.base_color_texture() {
                let coords = reader
                    .read_tex_coords(t.tex_coord())
                    .context("missing texture coordinates")?
                    .into_f32();
                ensure!(coords.len() == vertices.len(), "bad UV count");
                for (v, [u, w]) in vertices.iter_mut().zip(coords) {
                    v[3] = u;
                    v[4] = w;
                }
                let gltf::image::Source::View { view, .. } = t.texture().source().source() else {
                    anyhow::bail!("external textures unsupported")
                };
                let bytes = bin
                    .get(view.offset()..view.offset() + view.length())
                    .context("bad embedded texture")?;
                let reader =
                    image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
                let (w, h) = reader.into_dimensions()?;
                pixels += w as u64 * h as u64;
                ensure!(pixels <= 16777216, "textures too large");
                Some(image::load_from_memory(bytes)?.into_rgba8())
            } else {
                None
            };
            rig.part(index);
            parts.push(Mesh {
                vertices,
                indices,
                texture,
                color: mat.base_color_factor(),
            });
        }
    }
    ensure!(total > 0, "empty model");
    rig.load(&file, bin, &seen)?;
    // Violet's baked projections already use a one-unit camera frame.
    if rig.clips().next().is_none()
        && file.as_json().asset.generator.as_deref() != Some("Violet Cycles projection")
    {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = -min;
        for v in parts.iter().flat_map(|m| &m.vertices) {
            let p = Vec3::from_slice(v);
            min = min.min(p);
            max = max.max(p);
        }
        let size = (max - min).max_element();
        ensure!(size.is_finite() && size > 0., "invalid bounds");
        for v in parts.iter_mut().flat_map(|m| &mut m.vertices) {
            let p = (Vec3::from_slice(v) - (min + max) * 0.5) * (0.9 / size);
            v[..3].copy_from_slice(&p.to_array());
        }
    }
    Ok(Model { meshes: parts, rig })
}
#[test]
fn names() {
    assert!(destination("../oops", "x").is_err());
    assert!(destination("Violet", "a/b").is_err());
    assert!(destination("Violet", "org.kde.kate").is_ok())
}
