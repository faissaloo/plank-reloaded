use crate::{
    Dock,
    models::{Icon, Studio},
    ui::Effect,
};
use anyhow::{Context, Result, ensure};
use glow::{self as gl, HasContext};
use khronos_egl as egl;
use std::collections::HashMap;
use wayland_client::{Connection, Proxy, protocol::wl_surface::WlSurface};
use wayland_egl::WlEglSurface;

pub const HEIGHT: i32 = 540;
#[derive(Clone, Copy)]
pub struct Shelf {
    pub width: f32,
    pub scale: f32,
    pub divider: f32,
}
pub struct Layout {
    pub left: f32,
    pub width: f32,
    pub scale: f32,
    pub centers: Vec<f32>,
}
impl Layout {
    pub fn new(screen: i32, count: usize, size: u32) -> Self {
        let natural = 82. * count as f32 + 98.;
        let scale = (screen as f32 / natural).min(size as f32 / 76.);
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
            (x as f32 - c).abs() < 41. * self.scale && h >= 0. && h <= 110. * self.scale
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
    particles: gl::Program,
    icons: HashMap<String, Icon>,
    studio: Studio,
}
impl Renderer {
    pub fn new(conn: &Connection, wl: &WlSurface) -> Result<Self> {
        ensure!(wayland_egl::is_available(), "missing libwayland-egl");
        let window = WlEglSurface::new(wl.id(), 1, 1)?;
        let native = window.ptr().cast_mut();
        // The Wayland connection and native window outlive EGL.
        unsafe { Self::init(conn.backend().display_ptr().cast(), native, Some(window)) }
    }

    pub fn x11(id: u32) -> Result<Self> {
        // EGL opens the default X display and uses the mapped XID as a drawable.
        unsafe { Self::init(egl::DEFAULT_DISPLAY, id as usize as *mut _, None) }
    }

    unsafe fn init(
        display_ptr: egl::NativeDisplayType,
        native: egl::NativeWindowType,
        window: Option<WlEglSurface>,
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
            let program = program(
                &gl,
                include_str!("shelf.vert"),
                concat!(include_str!("effects.glsl"), include_str!("shelf.frag")),
            )?;
            let particles = self::program(
                &gl,
                include_str!("particles.vert"),
                include_str!("particles.frag"),
            )?;
            let studio = Studio::new(&gl)?;
            gl.use_program(Some(program));
            gl.enable(gl::BLEND);
            gl.blend_func(gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
            Ok(Self {
                egl,
                display,
                context,
                surface,
                window,
                gl,
                program,
                icons: HashMap::new(),
                studio,
                particles,
            })
        }
    }
    pub fn draw(&mut self, d: &Dock) -> Result<()> {
        let (width, scale, pins, zoom) = (d.width, d.scale, &d.pins, &d.zoom);
        let shelf = d.shelf.expect("animate computes the shelf before drawing");
        let left = (width as f32 - shelf.width) / 2.;
        let g = &self.gl;
        self.icons.retain(|id, icon| {
            if pins.iter().any(|p| p.id() == *id)
                || d.departure.as_ref().is_some_and(|f| f.id == *id)
            {
                true
            } else {
                icon.delete(g);
                false
            }
        });
        for (i, pin) in pins.iter().enumerate() {
            let icon = match self.icons.entry(pin.id()) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => e.insert(Icon::load(g, pin)?),
            };
            let mut angle = if d.bounce.is_some_and(|b| b.0 == i) {
                d.pose
            } else {
                [0.; 4]
            };
            if d.prefs.motion {
                angle[0] += zoom[i] * 0.20;
                angle[1] += zoom[i] * 0.084;
            }
            let hover = if d.prefs.motion && d.hover == Some(i) {
                zoom[i]
            } else {
                0.
            };
            let launch = d.bounce.filter(|b| b.0 == i).map(|_| d.launch_phase);
            self.studio.pose(g, icon, angle, hover, launch)?;
        }
        unsafe {
            g.use_program(Some(self.program));
        }
        let s = shelf.scale;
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
            if d.hidden_fraction < 1. {
                let t = d.hidden_fraction;
                let offset = t * t * (3. - 2. * t) * ((d.prefs.thickness as f32 + 101.) * s + 2.);
                g.uniform_1_f32(uniform("hideOffset").as_ref(), offset);
                let [r, green, b] = d.prefs.color.map(|v| v as f32 / 255.);
                g.uniform_3_f32(uniform("shelf").as_ref(), r, green, b);
                g.uniform_1_f32(
                    uniform("reflection").as_ref(),
                    d.prefs.reflection as f32 / 100.,
                );
                let lip = (d.prefs.thickness as f32 * s).round();
                let rise = lip - 6. * s;
                quad(0, left, lip, shelf.width, 59. * s + rise * 0.10);
                for x in [left + 110. * s, shelf.divider] {
                    quad(3, x, rise + 10. * s, 12. * s, 42. * s);
                }
                let mag = d.prefs.zoom as f32 / 100.;
                let extra = zoom.iter().sum::<f32>() * 76. * s * mag;
                let mut shift = -extra / 2.;
                let spread = if extra > 0. {
                    (2. * left / extra).min(1.)
                } else {
                    1.
                };
                let mut order: Vec<_> = (0..pins.len()).collect();
                if d.dragged
                    && let Some((i, _)) = d.pressed
                {
                    order.remove(i);
                    order.push(i);
                }
                for i in order {
                    let motion = &d.shifts[&pins[i].id()];
                    let (base, lift) = (motion.x, motion.lift);
                    let icon_scale = s * motion.scale();
                    let grow = zoom[i] * 76. * s * mag;
                    let x = base + (shift + grow * 0.5) * spread;
                    shift += grow;
                    let hop = d.bounce.filter(|b| b.0 == i).map_or(0., |b| b.1);
                    let detached = d.pressed == Some((i, 1)) && d.removing();
                    if !detached {
                        quad(
                            2,
                            x - 40. * icon_scale,
                            rise + 22. * s - 7. * icon_scale,
                            80. * icon_scale,
                            14. * icon_scale,
                        );
                    }
                    let fit = if d.bounce.is_some_and(|b| b.0 == i) {
                        pose_fit(d.pose)
                    } else {
                        1.
                    };
                    let size = 76. * icon_scale * (1. + zoom[i] * mag);
                    let foot = lift + rise + (24. + 6. * zoom[i] + hop * 34.) * s;
                    // Correct for centre-based mesh scaling so jelly stretches from the foot.
                    let stretch = if d.bounce.is_some_and(|b| b.0 == i) {
                        0.38 * d.pose[2]
                    } else {
                        0.
                    };
                    let y = foot - pins[i].margin * size / 76.
                        + stretch * size * (0.5 - pins[i].margin / 76.);
                    g.bind_texture(gl::TEXTURE_2D, Some(self.icons[&pins[i].id()].texture));
                    g.uniform_1_f32(strength.as_ref(), if i == 0 { 1.35 } else { 1. });
                    let y = y - size * (fit - 1.) * 0.5;
                    let size = size * fit;
                    if !detached {
                        quad(5, x - size / 2., 2. * rise + 48. * s - y - s, size, -size);
                    }
                    quad(6, x - size / 2., y, size, size);
                    if !detached && d.tasks_for(i).next().is_some() {
                        quad(
                            4,
                            x - 18. * icon_scale,
                            lip,
                            36. * icon_scale,
                            12. * icon_scale,
                        )
                    }
                }
                quad(1, left, 0., shelf.width, lip);
                if let Some(f) = &d.departure
                    && let Some(icon) = self.icons.get(&f.id)
                {
                    let side = f.size * 3.4;
                    g.bind_texture(gl::TEXTURE_2D, Some(icon.texture));
                    let progress = f.progress();
                    if f.includes(Effect::Puff) || f.includes(Effect::Glitch) {
                        g.uniform_1_i32(uniform("effect").as_ref(), f.mask);
                        g.uniform_1_f32(uniform("progress").as_ref(), progress);
                        quad(7, f.x - side / 2., f.y - side / 2., side, side);
                    }
                    if f.includes(Effect::Explosion)
                        || f.includes(Effect::Fire)
                        || f.includes(Effect::Disintegrate)
                    {
                        g.use_program(Some(self.particles));
                        let loc = |name| g.get_uniform_location(self.particles, name);
                        g.active_texture(gl::TEXTURE1);
                        g.bind_texture(gl::TEXTURE_2D, icon.surface.or(Some(icon.texture)));
                        g.uniform_1_i32(loc("surface").as_ref(), 1);
                        g.uniform_1_i32(loc("hasMesh").as_ref(), icon.surface.is_some() as i32);
                        g.uniform_1_i32(loc("effect").as_ref(), f.mask);
                        g.uniform_1_f32(loc("progress").as_ref(), progress);
                        g.uniform_2_f32(loc("viewport").as_ref(), width as f32, HEIGHT as f32);
                        // Oversample rotating shards to prevent cracks between
                        // adjacent points as the projected surface turns.
                        let density = if f.includes(Effect::Explosion) {
                            1.5
                        } else {
                            1.
                        };
                        let grid = (density * f.size).ceil() as i32;
                        g.uniform_1_i32(loc("grid").as_ref(), grid);
                        g.uniform_4_f32(loc("source").as_ref(), f.x, f.y, f.size, scale as f32);
                        g.draw_arrays(gl::POINTS, 0, grid * grid);
                        g.bind_texture(gl::TEXTURE_2D, None);
                        g.active_texture(gl::TEXTURE0);
                        g.use_program(Some(self.program));
                    }
                }
                if let Some((x, y, img)) = crate::ui::overlay(d) {
                    let (w, h) = img.dimensions();
                    let tex = crate::models::upload(g, img)?;
                    g.uniform_1_f32(strength.as_ref(), 1.);
                    quad(6, x as f32, y as f32, w as f32, h as f32);
                    g.delete_texture(tex);
                }
            }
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
        let l = Layout::new(width, 12, 86);
        assert!(l.left >= 0. && l.width <= width as f32);
        for (i, x) in l.centers.iter().enumerate() {
            assert_eq!(l.hit(*x as f64, (HEIGHT - 20) as f64), Some(i))
        }
        assert_eq!(l.hit(0., 90.), None);
        assert_eq!(l.hit(l.centers[2] as f64, 0.), None);
    }
}

pub fn program(gl: &gl::Context, vertex: &str, fragment: &str) -> Result<gl::Program> {
    unsafe {
        let program = gl.create_program().map_err(anyhow::Error::msg)?;
        for (kind, src) in [(gl::VERTEX_SHADER, vertex), (gl::FRAGMENT_SHADER, fragment)] {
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
        Ok(program)
    }
}

// Leave room inside the offscreen target for the deformed geometry.
fn pose_fit(p: [f32; 4]) -> f32 {
    1. + 0.55 * p[2].abs() + 0.36 * p[3].abs().min(1.)
}
