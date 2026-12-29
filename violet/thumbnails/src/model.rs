// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use glam::{Mat3, Vec3};
use glow::{self as gl, HasContext};
use khronos_egl as egl;
use live_icons::Mesh;

fn mesh(path: &Path) -> Result<Vec<Mesh>> {
    if extension(path) == "glb" {
        return live_icons::read(path);
    }
    ensure!(path.metadata()?.len() <= 32 << 20, "model exceeds 32 MiB");
    let data = fs::read(path)?;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let obj = extension(path) == "obj";
    let binary = !obj
        && data.len() >= 84
        && data.len() == 84 + 50 * u32::from_le_bytes(data[80..84].try_into()?) as usize;
    if binary {
        for tri in data[84..].chunks_exact(50) {
            for v in tri[12..48].chunks_exact(12) {
                let f = |i| f32::from_le_bytes(v[i..i + 4].try_into().unwrap());
                vertices.push([f(0), f(4), f(8), 0., 0.]);
            }
        }
    } else {
        for line in std::str::from_utf8(&data)?.lines() {
            let mut fields = line.split('#').next().unwrap().split_whitespace();
            match fields.next() {
                Some("v") if obj => vertices.push(vertex(fields)?),
                Some("vertex") if !obj => vertices.push(vertex(fields)?),
                Some("f") if obj => {
                    let mut face = Vec::new();
                    for field in fields {
                        let i = field.split('/').next().unwrap().parse::<i64>()?;
                        let n = vertices.len() as i64;
                        ensure!(i != 0 && i >= -n && i <= n && face.len() < 4096, "bad face");
                        face.push(if i < 0 {
                            (n + i) as u32
                        } else {
                            (i - 1) as u32
                        });
                    }
                    ensure!(face.len() >= 3, "short face");
                    for pair in face[1..].windows(2) {
                        indices.extend_from_slice(&[face[0], pair[0], pair[1]]);
                    }
                }
                _ => {}
            }
            ensure!(
                vertices.len() <= 1_500_000 && indices.len() <= 3_000_000,
                "model too complex"
            );
        }
    }
    if !obj {
        indices = (0..vertices.len() as u32).collect();
    }
    ensure!(
        !indices.is_empty() && indices.len() % 3 == 0,
        "missing triangles"
    );
    Ok(vec![Mesh {
        vertices,
        indices,
        texture: None,
        color: [0.42, 0.26, 0.82, 1.],
    }])
}
fn vertex<'a>(mut fields: impl Iterator<Item = &'a str>) -> Result<[f32; 5]> {
    let mut n = || -> Result<f32> { Ok(fields.next().context("short vertex")?.parse()?) };
    Ok([n()?, n()?, n()?, 0., 0.])
}
pub fn render(path: &Path) -> Result<RgbaImage> {
    let mut parts = mesh(path)?;
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = -lo;
    let mut total = 0;
    for m in &parts {
        total += m.indices.len();
        ensure!(total <= 4_000_000, "too many triangles");
        for v in &m.vertices {
            let p = Vec3::from_slice(v);
            ensure!(p.is_finite(), "bad coordinates");
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    let size = hi - lo;
    // Most slicers use Z as the vertical axis. Keep flat XY drawings face-on.
    let camera = Mat3::from_rotation_x(0.38) * Mat3::from_rotation_y(-0.52);
    let rotation = if size.z < size.max_element() * 0.04 {
        Mat3::IDENTITY
    } else if extension(path) == "stl" {
        camera * Mat3::from_rotation_x(-std::f32::consts::FRAC_PI_2)
    } else {
        camera
    };
    let center = (hi + lo) * 0.5;
    lo = Vec3::splat(f32::INFINITY);
    hi = -lo;
    for v in parts.iter_mut().flat_map(|m| &mut m.vertices) {
        let p = rotation * (Vec3::from_slice(v) - center);
        ensure!(p.is_finite(), "bad transform");
        lo = lo.min(p);
        hi = hi.max(p);
        v[..3].copy_from_slice(&p.to_array());
    }
    let span = hi - lo;
    let extent = span.x.max(span.y);
    ensure!(extent.is_finite() && extent > 1e-10, "empty model");
    let scale = Vec3::new(1.86 / extent, 1.86 / extent, 1.86 / extent.max(span.z));
    for v in parts.iter_mut().flat_map(|m| &mut m.vertices) {
        let p = (Vec3::from_slice(v) - (hi + lo) * 0.5) * scale;
        v[..3].copy_from_slice(&p.to_array());
    }
    // This short-lived process owns one offscreen ES3 context. No window system required.
    unsafe { draw(parts) }
}
const VERT: &str = r#"#version 300 es
layout(location=0) in vec3 position;
layout(location=1) in vec2 uv;
out vec3 p;
out vec2 st;
void main(){ p=position; st=uv; gl_Position=vec4(p.x,-p.y,-p.z,1.0); }"#;
const FRAG: &str = r#"#version 300 es
precision highp float;
in vec3 p;
in vec2 st;
uniform vec4 base;
uniform sampler2D img;
uniform bool mapped;
out vec4 pixel;
void main(){
 vec3 n=normalize(cross(dFdx(p),dFdy(p)));
 if(n.z<0.0)n=-n;
 vec3 key=normalize(vec3(-0.6,0.85,0.66));
 vec3 rim=normalize(vec3(0.9,0.45,-0.3));
 vec4 c=base;
 if(mapped)c*=texture(img,st);
 if(c.a<0.1)discard;
 float spec=pow(max(dot(n,normalize(key+vec3(0,0,1))),0.0),28.0);
 vec3 lit=c.rgb*(0.25+0.82*max(dot(n,key),0.0))+vec3(0.18,0.24,0.4)*max(dot(n,rim),0.0)+0.32*spec;
 pixel=vec4(mapped?c.rgb:pow(lit,vec3(0.4545)),c.a);
}"#;
unsafe fn draw(parts: Vec<Mesh>) -> Result<RgbaImage> {
    unsafe {
        let egl = egl::DynamicInstance::<egl::EGL1_5>::load_required()?;
        const SURFACELESS_MESA: u32 = 0x31dd;
        let d =
            egl.get_platform_display(SURFACELESS_MESA, egl::DEFAULT_DISPLAY, &[egl::ATTRIB_NONE])?;
        egl.initialize(d)?;
        egl.bind_api(egl::OPENGL_ES_API)?;
        let config = egl
            .choose_first_config(
                d,
                &[
                    egl::SURFACE_TYPE,
                    egl::PBUFFER_BIT,
                    egl::RENDERABLE_TYPE,
                    egl::OPENGL_ES3_BIT,
                    egl::RED_SIZE,
                    8,
                    egl::GREEN_SIZE,
                    8,
                    egl::BLUE_SIZE,
                    8,
                    egl::ALPHA_SIZE,
                    8,
                    egl::DEPTH_SIZE,
                    24,
                    egl::NONE,
                ],
            )?
            .context("no EGL config")?;
        let ctx = egl.create_context(
            d,
            config,
            None,
            &[egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE],
        )?;
        const N: i32 = 768;
        let surface =
            egl.create_pbuffer_surface(d, config, &[egl::WIDTH, N, egl::HEIGHT, N, egl::NONE])?;
        egl.make_current(d, Some(surface), Some(surface), Some(ctx))?;
        let g = gl::Context::from_loader_function(|s| {
            egl.get_proc_address(s)
                .map_or(std::ptr::null(), |p| p as *const _)
        });
        if env::var_os("VIOLET_PREVIEW_DEBUG").is_some() {
            eprintln!("{}", g.get_parameter_string(gl::RENDERER));
        }
        let prog = g.create_program().map_err(anyhow::Error::msg)?;
        for (kind, src) in [(gl::VERTEX_SHADER, VERT), (gl::FRAGMENT_SHADER, FRAG)] {
            let sh = g.create_shader(kind).map_err(anyhow::Error::msg)?;
            g.shader_source(sh, src);
            g.compile_shader(sh);
            ensure!(
                g.get_shader_compile_status(sh),
                "{}",
                g.get_shader_info_log(sh)
            );
            g.attach_shader(prog, sh);
            g.delete_shader(sh);
        }
        g.link_program(prog);
        ensure!(
            g.get_program_link_status(prog),
            "{}",
            g.get_program_info_log(prog)
        );
        g.use_program(Some(prog));
        g.viewport(0, 0, N, N);
        g.enable(gl::DEPTH_TEST);
        g.clear_color(0., 0., 0., 0.);
        g.clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
        for target in [gl::ARRAY_BUFFER, gl::ELEMENT_ARRAY_BUFFER] {
            g.bind_buffer(target, Some(g.create_buffer().map_err(anyhow::Error::msg)?));
        }
        for (i, count, offset) in [(0, 3, 0), (1, 2, 12)] {
            g.enable_vertex_attrib_array(i);
            g.vertex_attrib_pointer_f32(i, count, gl::FLOAT, false, 20, offset);
        }
        g.bind_texture(
            gl::TEXTURE_2D,
            Some(g.create_texture().map_err(anyhow::Error::msg)?),
        );
        g.tex_parameter_i32(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR as i32);
        for m in parts {
            g.uniform_4_f32_slice(g.get_uniform_location(prog, "base").as_ref(), &m.color);
            g.uniform_1_i32(
                g.get_uniform_location(prog, "mapped").as_ref(),
                m.texture.is_some() as i32,
            );
            if let Some(t) = m.texture {
                g.tex_image_2d(
                    gl::TEXTURE_2D,
                    0,
                    gl::RGBA as i32,
                    t.width() as i32,
                    t.height() as i32,
                    0,
                    gl::RGBA,
                    gl::UNSIGNED_BYTE,
                    gl::PixelUnpackData::Slice(Some(&t)),
                );
            }
            g.buffer_data_u8_slice(
                gl::ARRAY_BUFFER,
                bytemuck::cast_slice(&m.vertices),
                gl::STATIC_DRAW,
            );
            g.buffer_data_u8_slice(
                gl::ELEMENT_ARRAY_BUFFER,
                bytemuck::cast_slice(&m.indices),
                gl::STATIC_DRAW,
            );
            g.draw_elements(gl::TRIANGLES, m.indices.len() as i32, gl::UNSIGNED_INT, 0);
        }
        let mut pixels = RgbaImage::new(N as u32, N as u32);
        g.read_pixels(
            0,
            0,
            N,
            N,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            gl::PixelPackData::Slice(Some(&mut pixels)),
        );
        ensure!(g.get_error() == gl::NO_ERROR, "GPU preview failed");
        egl.make_current(d, None, None, None)?;
        egl.destroy_surface(d, surface)?;
        egl.destroy_context(d, ctx)?;
        egl.terminate(d)?;
        Ok(pixels)
    }
}
