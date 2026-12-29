// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tiny_skia::*;

fn color(c: u32) -> Color {
    let [a, r, g, b] = c.to_be_bytes();
    Color::from_rgba8(r, g, b, a)
}
struct Art(Pixmap);
impl Art {
    fn new() -> Self {
        Self(Pixmap::new(512, 512).unwrap())
    }
    fn finish(self) -> RgbaImage {
        RgbaImage::from_fn(512, 512, |x, y| {
            let p = self.0.pixels()[(y * 512 + x) as usize].demultiply();
            image::Rgba([p.red(), p.green(), p.blue(), p.alpha()])
        })
    }
    fn fill(&mut self, path: tiny_skia::Path, stops: &[u32]) {
        let b = path.bounds();
        let mut paint = Paint::default();
        if stops.len() == 1 {
            paint.set_color(color(stops[0]));
        } else {
            paint.shader = LinearGradient::new(
                Point::from_xy(b.left(), b.top()),
                Point::from_xy(b.left() + b.width() * 0.16, b.bottom()),
                stops
                    .iter()
                    .enumerate()
                    .map(|(i, &c)| GradientStop::new(i as f32 / (stops.len() - 1) as f32, color(c)))
                    .collect(),
                SpreadMode::Pad,
                Transform::identity(),
            )
            .unwrap();
        }
        self.0.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: &[u32]) {
        self.fill(
            PathBuilder::from_rect(Rect::from_xywh(x, y, w, h).unwrap()),
            c,
        )
    }
    fn poly(&mut self, pts: &[(f32, f32)], c: &[u32]) {
        let mut p = PathBuilder::new();
        p.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            p.line_to(x, y);
        }
        p.close();
        self.fill(p.finish().unwrap(), c)
    }
    fn circle(&mut self, x: f32, y: f32, r: f32, c: &[u32]) {
        self.fill(PathBuilder::from_circle(x, y, r).unwrap(), c)
    }
    fn image(&mut self, im: RgbaImage, x: i32, y: i32, angle: f32) {
        let (w, h) = im.dimensions();
        let mut data = im.into_raw();
        for px in data.chunks_exact_mut(4) {
            let a = px[3] as u16;
            for v in &mut px[..3] {
                *v = (*v as u16 * a / 255) as u8;
            }
        }
        let transform =
            Transform::from_rotate_at(angle, x as f32 + w as f32 * 0.5, y as f32 + h as f32 * 0.5);
        let pix = PixmapRef::from_bytes(&data, w, h).unwrap();
        self.0.draw_pixmap(
            x,
            y,
            pix,
            &PixmapPaint {
                quality: FilterQuality::Bilinear,
                ..Default::default()
            },
            transform,
            None,
        )
    }
    fn shadow(&mut self, y: f32) {
        for i in 0..18 {
            let n = i as f32;
            self.fill(
                PathBuilder::from_oval(
                    Rect::from_xywh(18. + n * 4., y + n * 0.6, 476. - 8. * n, 40. - n * 1.2)
                        .unwrap(),
                )
                .unwrap(),
                &[0x0c110d23],
            );
        }
    }
    fn label(&mut self, text: &str) {
        let Ok(data) = fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf") else {
            return;
        };
        let Ok(font) = fontdue::Font::from_bytes(data, fontdue::FontSettings::default()) else {
            return;
        };
        let mut x = 484.
            - text
                .chars()
                .map(|ch| font.metrics(ch, 36.).advance_width)
                .sum::<f32>();
        self.rect(x - 12., 327., 496. - x, 52., &[0xde090713]);
        for ch in text.chars() {
            let (m, a) = font.rasterize(ch, 36.);
            for (i, v) in a.into_iter().enumerate() {
                if v > 0 {
                    let idx = (366 - m.height as i32 - m.ymin + i as i32 / m.width as i32) * 512
                        + x as i32
                        + m.xmin
                        + (i % m.width) as i32;
                    let c = self.0.pixels_mut().get_mut(idx as usize).unwrap();
                    let mix = |n: u8| n + ((255 - n as u16) * v as u16 / 255) as u8;
                    *c = PremultipliedColorU8::from_rgba(
                        mix(c.red()),
                        mix(c.green()),
                        mix(c.blue()),
                        255,
                    )
                    .unwrap();
                }
            }
            x += m.advance_width;
        }
    }
}
pub fn record(path: &std::path::Path) -> Result<RgbaImage> {
    let mut a = Art::new();
    a.shadow(430.);
    // A partly exposed pressed record with grooves and an amber paper label.
    a.circle(309., 253., 197., &[0xff090913]);
    a.circle(
        309.,
        253.,
        194.,
        &[0xff474957, 0xff090911, 0xff424355, 0xff10111b, 0xff151321],
    );
    for i in 0..39 {
        let r = 187. - i as f32 * 3.;
        let mut p = Paint::default();
        p.set_color(color(0x5289899e));
        a.0.stroke_path(
            &PathBuilder::from_circle(309., 253., r).unwrap(),
            &p,
            &Stroke::default(),
            Transform::identity(),
            None,
        );
    }
    a.circle(309., 253., 69., &[0xffffcb75, 0xffac5425]);
    a.rect(11., 72., 358., 374., &[0xff20192a, 0xff674867, 0xff241a32]);
    a.rect(10., 65., 356., 373., &[0xfffcf6ea, 0xffaea9bd, 0xffedeae2]);
    let art = frame(path, 0., 346, 360).ok().or_else(|| {
        [
            "cover.jpg",
            "folder.jpg",
            "cover.png",
            "front.jpg",
            "Cover.jpg",
        ]
        .iter()
        .find_map(|f| {
            let p = path.parent()?.join(f);
            if regular(&p) {
                frame(&p, 0., 346, 360).ok()
            } else {
                None
            }
        })
    });
    if let Some(cover) = art {
        a.image(cover, 15, 71, 0.);
    } else {
        let data = capture(
            media("/usr/bin/ffmpeg", path)?.arg("-i").arg(path).args([
                "-vn", "-t", "18", "-ac", "1", "-ar", "4000", "-f", "s16le", "pipe:1",
            ]),
            150000,
        )?;
        a.rect(15., 71., 346., 360., &[0xff4c2b89, 0xff221941, 0xff100f1c]);
        let peaks: Vec<_> = data
            .chunks(2 * (data.len() / 2).div_ceil(48))
            .map(|c| {
                c.chunks_exact(2)
                    .map(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs())
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        let max = (*peaks.iter().max().unwrap_or(&1)).max(1) as f32;
        for (i, v) in peaks.iter().enumerate() {
            let h = 4. + *v as f32 / max * 105.;
            a.rect(
                32. + i as f32 * 6.5,
                250. - h,
                4.5,
                h * 2.,
                &[0xffffda87, 0xffff8864, 0xffb799ff],
            );
        }
    }
    a.rect(16., 72., 10., 357., &[0x6613111c]);
    a.rect(27., 72., 2., 357., &[0x70ffffff]);
    a.poly(
        &[(12., 67.), (281., 67.), (80., 434.), (12., 434.)],
        &[0x38ffffff, 0x00ffffff],
    );
    Ok(a.finish())
}
pub fn film(path: &std::path::Path) -> Result<RgbaImage> {
    let seconds = capture(
        media("/usr/bin/ffprobe", path)?
            .args(["-show_entries", "format=duration", "-of", "csv=p=0"])
            .arg(path),
        128,
    )
    .ok()
    .and_then(|s| String::from_utf8(s).ok()?.trim().parse::<f64>().ok())
    .filter(|n| n.is_finite() && *n > 0. && *n < 360000.)
    .unwrap_or(0.);
    let mut a = Art::new();
    a.shadow(401.);
    a.rect(4., 89., 504., 337., &[0xff0b0911]);
    a.rect(
        5.,
        86.,
        502.,
        334.,
        &[0xff656571, 0xff13131b, 0xff05050d, 0xff32313c],
    );
    for i in 0..16 {
        for y in [96., 393.] {
            a.rect(
                14. + i as f32 * 30.5,
                y,
                18.,
                16.,
                &[0xff898899, 0xffe9e7ee],
            );
        }
    }
    let center = frame(path, seconds * 0.43, 380, 260).or_else(|_| frame(path, 0., 380, 260))?;
    a.image(center, 66, 123, 0.);
    for (at, x) in [(0.12, 6), (0.78, 454)] {
        if let Ok(side) = frame(path, seconds * at, 52, 260) {
            a.image(side, x, 123, 0.);
        }
    }
    if seconds > 0. {
        let s = seconds.round() as u32;
        a.label(&if s >= 3600 {
            format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
        } else {
            format!("{}:{:02}", s / 60, s % 60)
        });
    }
    Ok(a.finish())
}
pub fn folder(path: &std::path::Path) -> Result<RgbaImage> {
    let mut files: Vec<_> = fs::read_dir(path)?
        .take(96)
        .flatten()
        .filter(|e| {
            !e.file_name().as_encoded_bytes().starts_with(b".")
                && e.file_type().is_ok_and(|t| t.is_file())
        })
        .map(|e| e.path())
        .collect();
    files.sort();
    let mut a = Art::new();
    a.shadow(436.);
    a.poly(
        &[
            (28., 445.),
            (17., 79.),
            (33., 63.),
            (167., 63.),
            (202., 97.),
            (464., 97.),
            (478., 112.),
            (464., 447.),
        ],
        &[0xffeddbff, 0xff9771e5, 0xff4e2c8d, 0xff291751],
    );
    a.poly(
        &[(36., 438.), (26., 114.), (468., 114.), (456., 443.)],
        &[0xff9f84d6, 0xff28143f, 0xff150e28],
    );
    let mut pictures = Vec::new();
    for p in files
        .iter()
        .filter(|p| matches!(extension(p).as_str(), "png" | "jpg" | "jpeg" | "webp"))
        .take(4)
    {
        if let Ok(pic) = frame(p, 0., 174, 185) {
            pictures.push(pic);
            if pictures.len() == 2 {
                break;
            }
        }
    }
    if pictures.is_empty()
        && let Some(file) = files
            .iter()
            .find(|p| is_video(&extension(p)) || is_audio(&extension(p)))
        && let Ok(pic) = frame(file, 0., 174, 185)
    {
        pictures.push(pic);
    }
    if pictures.is_empty() && files.is_empty() {
        bail!("no previewable files")
    }
    for i in 0..2 {
        let mut page = Art::new();
        page.rect(0., 0., 190., 230., &[0xfffdf8f2, 0xffc3c1d0]);
        if let Some(pic) = pictures.pop() {
            page.image(pic, 8, 8, 0.);
        } else {
            page.rect(18., 30., 86., 13., &[0xff8863bb]);
            for j in 0..10 {
                page.rect(
                    18.,
                    58. + j as f32 * 13.,
                    if j % 4 == 3 { 98. } else { 151. },
                    5.,
                    &[0xff716e83],
                );
            }
        }
        a.image(
            image::imageops::crop_imm(&page.finish(), 0, 0, 190, 230).to_image(),
            [72, 238][i],
            [101, 67][i],
            [-10., 9.][i],
        );
    }
    a.poly(
        &[
            (30., 456.),
            (4., 203.),
            (16., 191.),
            (196., 191.),
            (229., 219.),
            (498., 219.),
            (506., 233.),
            (474., 456.),
        ],
        &[0xffeadfff, 0xffad8bee, 0xff5930a2, 0xff452578],
    );
    a.poly(
        &[
            (39., 444.),
            (14., 203.),
            (192., 203.),
            (226., 231.),
            (495., 231.),
            (466., 444.),
        ],
        &[0xffc8acff, 0xff9370df, 0xff6c46b7, 0xff593594],
    );
    a.poly(
        &[
            (19., 209.),
            (190., 209.),
            (223., 237.),
            (478., 237.),
            (29., 312.),
        ],
        &[0x43ffffff, 0x03ffffff],
    );
    a.rect(311., 270., 125., 35., &[0xff84521e, 0xffffdd89, 0xffbe8236]);
    a.rect(318., 276., 111., 22., &[0xff633f22, 0xffa56c37]);
    a.rect(321., 279., 105., 17., &[0xffe0cfb1, 0xfffff7db]);
    Ok(a.finish())
}
