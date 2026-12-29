//! Depth-render each pose once. Both the shelf reflection and icon sample that view.
use crate::Pin;
use anyhow::{Result, ensure};
use glow::{self as gl, HasContext};
const SIDE: i32 = 256;
pub struct Studio {
    program: gl::Program,
    fbo: gl::Framebuffer,
}
struct Part {
    vao: gl::VertexArray,
    vertices: gl::Buffer,
    indices: gl::Buffer,
    count: i32,
    material: gl::Texture,
    color: [f32; 4],
}
pub struct Icon {
    pub texture: gl::Texture,
    pub surface: Option<gl::Texture>,
    parts: Vec<Part>,
    rig: live_icons::Rig,
    pose: Option<Pose>,
}
#[derive(Clone, Copy, PartialEq)]
struct Pose {
    angle: [f32; 4],
    clip: Option<(&'static str, f32)>,
}
pub fn upload(g: &gl::Context, mut pixels: image::RgbaImage) -> Result<gl::Texture> {
    for p in pixels.pixels_mut() {
        let a = p[3] as u16;
        for c in &mut p.0[..3] {
            *c = ((*c as u16 * a + 127) / 255) as u8;
        }
    }
    unsafe {
        let tex = g.create_texture().map_err(anyhow::Error::msg)?;
        g.bind_texture(gl::TEXTURE_2D, Some(tex));
        g.tex_image_2d(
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
        g.generate_mipmap(gl::TEXTURE_2D);
        for axis in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T] {
            g.tex_parameter_i32(gl::TEXTURE_2D, axis, gl::CLAMP_TO_EDGE as i32);
        }
        g.tex_parameter_i32(
            gl::TEXTURE_2D,
            gl::TEXTURE_MIN_FILTER,
            gl::LINEAR_MIPMAP_LINEAR as i32,
        );
        Ok(tex)
    }
}
impl Icon {
    pub fn load(g: &gl::Context, pin: &Pin) -> Result<Self> {
        let mut parts = vec![];
        let mut rig = live_icons::Rig::default();
        let theme = std::env::var("LIVE_ICON_THEME").unwrap_or_else(|_| "Violet".into());
        if let Some(path) = live_icons::find(&theme, &[&pin.icon, &pin.name, &pin.id()]) {
            match live_icons::load(&path) {
                Err(e) => eprintln!("{}: {e}", path.display()),
                Ok(model) => {
                    rig = model.rig;
                    for m in model.meshes {
                        unsafe {
                            let vao = g.create_vertex_array().map_err(anyhow::Error::msg)?;
                            g.bind_vertex_array(Some(vao));
                            let vertices = g.create_buffer().map_err(anyhow::Error::msg)?;
                            g.bind_buffer(gl::ARRAY_BUFFER, Some(vertices));
                            g.buffer_data_u8_slice(
                                gl::ARRAY_BUFFER,
                                bytemuck::cast_slice(&m.vertices),
                                gl::STATIC_DRAW,
                            );
                            let indices = g.create_buffer().map_err(anyhow::Error::msg)?;
                            g.bind_buffer(gl::ELEMENT_ARRAY_BUFFER, Some(indices));
                            g.buffer_data_u8_slice(
                                gl::ELEMENT_ARRAY_BUFFER,
                                bytemuck::cast_slice(&m.indices),
                                gl::STATIC_DRAW,
                            );
                            for (i, n, offset) in [(0, 3, 0), (1, 2, 12)] {
                                g.enable_vertex_attrib_array(i);
                                g.vertex_attrib_pointer_f32(i, n, gl::FLOAT, false, 20, offset);
                            }
                            g.bind_vertex_array(None);
                            let material = upload(
                                g,
                                m.texture.unwrap_or_else(|| {
                                    image::RgbaImage::from_pixel(1, 1, image::Rgba([255; 4]))
                                }),
                            )?;
                            parts.push(Part {
                                vao,
                                vertices,
                                indices,
                                count: m.indices.len() as i32,
                                material,
                                color: m.color,
                            });
                        }
                    }
                }
            }
        }
        let pixels = if parts.is_empty() {
            pin.fallback()?
        } else {
            image::RgbaImage::new(SIDE as u32, SIDE as u32)
        };
        Ok(Self {
            surface: if parts.is_empty() {
                None
            } else {
                unsafe {
                    let tex = g.create_texture().map_err(anyhow::Error::msg)?;
                    g.bind_texture(gl::TEXTURE_2D, Some(tex));
                    g.tex_storage_2d(gl::TEXTURE_2D, 1, gl::RGBA8, SIDE, SIDE);
                    g.tex_parameter_i32(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::NEAREST as i32);
                    g.tex_parameter_i32(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::NEAREST as i32);
                    Some(tex)
                }
            },
            texture: upload(g, pixels)?,
            parts,
            rig,
            pose: None,
        })
    }
    pub fn delete(&self, g: &gl::Context) {
        unsafe {
            for p in &self.parts {
                g.delete_vertex_array(p.vao);
                g.delete_buffer(p.vertices);
                g.delete_buffer(p.indices);
                g.delete_texture(p.material)
            }
            if let Some(tex) = self.surface {
                g.delete_texture(tex);
            }
            g.delete_texture(self.texture);
        }
    }
}
impl Studio {
    pub fn new(g: &gl::Context) -> Result<Self> {
        unsafe {
            let program =
                crate::render::program(g, include_str!("model.vert"), include_str!("model.frag"))?;
            let fbo = g.create_framebuffer().map_err(anyhow::Error::msg)?;
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(fbo));
            let depth = g.create_renderbuffer().map_err(anyhow::Error::msg)?;
            g.bind_renderbuffer(gl::RENDERBUFFER, Some(depth));
            g.renderbuffer_storage(gl::RENDERBUFFER, gl::DEPTH_COMPONENT24, SIDE, SIDE);
            g.framebuffer_renderbuffer(
                gl::FRAMEBUFFER,
                gl::DEPTH_ATTACHMENT,
                gl::RENDERBUFFER,
                Some(depth),
            );
            g.bind_framebuffer(gl::FRAMEBUFFER, None);
            Ok(Self { program, fbo })
        }
    }
    pub fn pose(
        &self,
        g: &gl::Context,
        icon: &mut Icon,
        angle: [f32; 4],
        hover: f32,
        launch: Option<f32>,
    ) -> Result<()> {
        let clip = if let Some(t) = launch
            && icon.rig.has("launch")
        {
            Some(("launch", t))
        } else if hover > 0. && icon.rig.has("hover") {
            Some(("hover", hover))
        } else {
            None
        };
        let pose = Pose { angle, clip };
        if icon.parts.is_empty() || icon.pose == Some(pose) {
            return Ok(());
        }
        unsafe {
            g.use_program(Some(self.program));
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(self.fbo));
            g.framebuffer_texture_2d(
                gl::FRAMEBUFFER,
                gl::COLOR_ATTACHMENT0,
                gl::TEXTURE_2D,
                Some(icon.texture),
                0,
            );
            g.framebuffer_texture_2d(
                gl::FRAMEBUFFER,
                gl::COLOR_ATTACHMENT1,
                gl::TEXTURE_2D,
                icon.surface,
                0,
            );
            g.draw_buffers(&[gl::COLOR_ATTACHMENT0, gl::COLOR_ATTACHMENT1]);
            ensure!(
                g.check_framebuffer_status(gl::FRAMEBUFFER) == gl::FRAMEBUFFER_COMPLETE,
                "incomplete model framebuffer"
            );
            g.viewport(0, 0, SIDE, SIDE);
            g.enable(gl::DEPTH_TEST);
            g.disable(gl::BLEND);
            g.clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
            g.uniform_4_f32_slice(
                g.get_uniform_location(self.program, "pose").as_ref(),
                &angle,
            );
            let transforms = clip.and_then(|(name, t)| icon.rig.sample(name, t));
            let location = g.get_uniform_location(self.program, "part");
            const IDENTITY: [f32; 16] = [
                1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
            ];
            for (i, p) in icon.parts.iter().enumerate() {
                let matrix = transforms.as_ref().map_or(&IDENTITY, |v| &v[i]);
                g.uniform_matrix_4_f32_slice(location.as_ref(), false, matrix);
                g.uniform_4_f32_slice(
                    g.get_uniform_location(self.program, "tint").as_ref(),
                    &p.color,
                );
                g.bind_texture(gl::TEXTURE_2D, Some(p.material));
                g.bind_vertex_array(Some(p.vao));
                g.draw_elements(gl::TRIANGLES, p.count, gl::UNSIGNED_INT, 0);
            }
            g.bind_vertex_array(None);
            g.disable(gl::DEPTH_TEST);
            g.enable(gl::BLEND);
            g.bind_framebuffer(gl::FRAMEBUFFER, None);
            g.bind_texture(gl::TEXTURE_2D, Some(icon.texture));
            g.generate_mipmap(gl::TEXTURE_2D);
            icon.pose = Some(pose);
        }
        Ok(())
    }
}
