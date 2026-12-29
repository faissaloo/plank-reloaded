use crate::pins::Pin;
use anyhow::{Context, Result, ensure};
use glow::{self as gl, HasContext};
use khronos_egl as egl;
use wayland_client::{Connection, Proxy, protocol::wl_surface::WlSurface};
use wayland_egl::WlEglSurface;

pub const HEIGHT: i32 = 128;
pub struct Layout {
    pub left: f32,
    pub width: f32,
    pub scale: f32,
    pub centers: Vec<f32>,
}
impl Layout {
    pub fn new(screen: i32, count: usize) -> Self {
        let natural = 82. * count as f32 + 98.;
        let scale = (screen as f32 / natural).min(1.13);
        let width = natural * scale;
        let left = (screen as f32 - width) * 0.5;
        let centers = (0..count)
            .map(|i| {
                let gap = if i == 0 {
                    0.
                } else if i == count - 1 {
                    48.
                } else {
                    24.
                };
                left + (63. + 82. * i as f32 + gap) * scale
            })
            .collect();
        Self {
            left,
            width,
            scale,
            centers,
        }
    }
    pub fn hit(&self, x: f64, y: f64) -> Option<usize> {
        let h = HEIGHT as f32 - y as f32;
        self.centers.iter().position(|c| {
            (x as f32 - c).abs() < 41. * self.scale
                && h >= 5. * self.scale
                && h <= 110. * self.scale
        })
    }
}

pub struct Renderer {
    egl: egl::DynamicInstance<egl::EGL1_4>,
    display: egl::Display,
    context: egl::Context,
    surface: egl::Surface,
    window: Option<WlEglSurface>,
    gl: gl::Context,
    program: gl::Program,
    textures: Vec<gl::Texture>,
}
impl Renderer {
    pub fn new(conn: &Connection, wl: &WlSurface, pins: &[Pin]) -> Result<Self> {
        ensure!(wayland_egl::is_available(), "missing libwayland-egl");
        let window = WlEglSurface::new(wl.id(), 1, 1)?;
        let native = window.ptr().cast_mut();
        // The Wayland connection and native window outlive EGL.
        unsafe {
            Self::init(
                conn.backend().display_ptr().cast(),
                native,
                Some(window),
                pins,
            )
        }
    }

    #[cfg(feature = "x11")]
    pub fn x11(id: u32, pins: &[Pin]) -> Result<Self> {
        // EGL opens the default X display and uses the mapped XID as a drawable.
        unsafe { Self::init(egl::DEFAULT_DISPLAY, id as usize as *mut _, None, pins) }
    }

    unsafe fn init(
        display_ptr: egl::NativeDisplayType,
        native: egl::NativeWindowType,
        window: Option<WlEglSurface>,
        pins: &[Pin],
    ) -> Result<Self> {
        unsafe {
            let egl = egl::DynamicInstance::<egl::EGL1_4>::load_required()?;
            let display = egl.get_display(display_ptr).context("EGL display")?;
            egl.initialize(display)?;
            egl.bind_api(egl::OPENGL_ES_API)?;
            let config = egl
                .choose_first_config(
                    display,
                    &[
                        egl::SURFACE_TYPE,
                        egl::WINDOW_BIT,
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
                        egl::NONE,
                    ],
                )?
                .context("no transparent GLES 3 config")?;
            let context = egl.create_context(
                display,
                config,
                None,
                &[egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE],
            )?;
            let surface = egl.create_window_surface(display, config, native, None)?;
            egl.make_current(display, Some(surface), Some(surface), Some(context))?;
            let gl = gl::Context::from_loader_function(|s| {
                egl.get_proc_address(s)
                    .map_or(std::ptr::null(), |f| f as *const _)
            });
            eprintln!("Violet GLES: {}", gl.get_parameter_string(gl::RENDERER));
            let program = gl.create_program().map_err(anyhow::Error::msg)?;
            for (kind, src) in [
                (gl::VERTEX_SHADER, include_str!("shelf.vert")),
                (gl::FRAGMENT_SHADER, include_str!("shelf.frag")),
            ] {
                let shader = gl.create_shader(kind).map_err(anyhow::Error::msg)?;
                gl.shader_source(shader, src);
                gl.compile_shader(shader);
                ensure!(
                    gl.get_shader_compile_status(shader),
                    "{}",
                    gl.get_shader_info_log(shader)
                );
                gl.attach_shader(program, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(program);
            ensure!(
                gl.get_program_link_status(program),
                "{}",
                gl.get_program_info_log(program)
            );
            gl.use_program(Some(program));
            gl.enable(gl::BLEND);
            gl.blend_func(gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
            let mut textures = Vec::new();
            for pin in pins {
                let mut pixels = image::load_from_memory(pin.png)?.into_rgba8();
                for p in pixels.pixels_mut() {
                    let a = p[3] as u16;
                    for c in &mut p.0[..3] {
                        *c = ((*c as u16 * a + 127) / 255) as u8;
                    }
                }
                let tex = gl.create_texture().map_err(anyhow::Error::msg)?;
                gl.bind_texture(gl::TEXTURE_2D, Some(tex));
                gl.tex_image_2d(
                    gl::TEXTURE_2D,
                    0,
                    gl::RGBA as i32,
                    pixels.width() as i32,
                    pixels.height() as i32,
                    0,
                    gl::RGBA,
                    gl::UNSIGNED_BYTE,
                    gl::PixelUnpackData::Slice(Some(&pixels)),
                );
                gl.generate_mipmap(gl::TEXTURE_2D);
                gl.tex_parameter_i32(
                    gl::TEXTURE_2D,
                    gl::TEXTURE_MIN_FILTER,
                    gl::LINEAR_MIPMAP_LINEAR as i32,
                );
                textures.push(tex);
            }
            Ok(Self {
                egl,
                display,
                context,
                surface,
                window,
                gl,
                program,
                textures,
            })
        }
    }
    pub fn draw(
        &self,
        width: i32,
        scale: i32,
        pins: &[Pin],
        zoom: &[f32],
        running: &[bool],
    ) -> Result<()> {
        let l = Layout::new(width, pins.len());
        let s = l.scale;
        if let Some(window) = &self.window {
            window.resize(width * scale, HEIGHT * scale, 0, 0);
        }
        // All quads share the current context and use logical bottom-left coordinates.
        unsafe {
            let g = &self.gl;
            g.viewport(0, 0, width * scale, HEIGHT * scale);
            g.clear_color(0., 0., 0., 0.);
            g.clear(gl::COLOR_BUFFER_BIT);
            let uniform = |name| g.get_uniform_location(self.program, name);
            g.uniform_2_f32(uniform("viewport").as_ref(), width as f32, HEIGHT as f32);
            let rect = uniform("rect");
            let mode = uniform("mode");
            let strength = uniform("strength");
            let quad = |kind, x, y, w, h| {
                g.uniform_1_i32(mode.as_ref(), kind);
                g.uniform_4_f32(rect.as_ref(), x, y, w, h);
                g.draw_arrays(gl::TRIANGLE_STRIP, 0, 4)
            };
            quad(0, l.left, 6. * s, l.width, 59. * s);
            for (i, &x) in l.centers.iter().enumerate() {
                if i == 0 || i == pins.len() - 2 {
                    quad(3, x + 47. * s, 10. * s, 12. * s, 42. * s)
                }
                quad(2, x - 40. * s, 15. * s, 80. * s, 14. * s);
                let size = 76. * s * (1. + zoom[i] * 0.12);
                let foot = (24. + 6. * zoom[i]) * s;
                let y = foot - pins[i].margin * size / 76.;
                g.bind_texture(gl::TEXTURE_2D, Some(self.textures[i]));
                g.uniform_1_f32(strength.as_ref(), if i == 0 { 1.35 } else { 1. });
                quad(5, x - size / 2., 2. * foot - y - s, size, -size);
                quad(6, x - size / 2., y, size, size);
                if running[i] {
                    quad(4, x - 18. * s, 6. * s, 36. * s, 12. * s)
                }
            }
            quad(1, l.left, 0., l.width, 6. * s);
            ensure!(g.get_error() == gl::NO_ERROR, "GLES draw failed");
        }
        self.egl.swap_buffers(self.display, self.surface)?;
        Ok(())
    }
}
impl Drop for Renderer {
    fn drop(&mut self) {
        let _ = self.egl.make_current(self.display, None, None, None);
        let _ = self.egl.destroy_surface(self.display, self.surface);
        let _ = self.egl.destroy_context(self.display, self.context);
        let _ = self.egl.terminate(self.display);
    }
}
#[test]
fn layout() {
    for width in [360, 1280, 3840] {
        let l = Layout::new(width, 12);
        assert!(l.left >= 0. && l.width <= width as f32);
        for (i, x) in l.centers.iter().enumerate() {
            assert_eq!(l.hit(*x as f64, 100.), Some(i))
        }
        assert_eq!(l.hit(0., 90.), None);
        assert_eq!(l.hit(l.centers[2] as f64, 0.), None);
    }
}
