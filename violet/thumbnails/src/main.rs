// SPDX-License-Identifier: GPL-3.0-or-later
mod artwork;
mod model;
use anyhow::{Context, Result, bail, ensure};
use image::{ImageFormat, RgbaImage, imageops::FilterType};
use std::{
    env, fs,
    io::Read,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

// The file manager supplies a local path, a temporary PNG path and the requested edge.
fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let path = PathBuf::from(args.next().context("missing input")?);
    let out = PathBuf::from(args.next().context("missing output")?);
    let size = args
        .next()
        .context("missing size")?
        .to_string_lossy()
        .parse::<u32>()?
        .clamp(16, 512);
    ensure!(path.is_absolute() && !path.is_symlink(), "local files only");
    let meta = path.metadata()?;
    let mut img = if meta.is_dir() {
        artwork::folder(&path)?
    } else {
        ensure!(meta.is_file(), "not a regular file");
        let ext = extension(&path);
        match ext.as_str() {
            "exe" | "dll" | "scr" | "cpl" => kde(&path, "windowsexethumbnail", size)?,
            "glb" | "stl" | "obj" => model::render(&path)?,
            _ if is_audio(&ext) => artwork::record(&path)?,
            _ if is_video(&ext) => artwork::film(&path)?,
            _ => bail!("unsupported file"),
        }
    };
    let edge = img.width().max(img.height());
    if edge > size {
        // Filter premultiplied pixels so transparent edges don't acquire dark fringes.
        for p in img.pixels_mut() {
            let a = p[3] as u16;
            for v in &mut p.0[..3] {
                *v = ((*v as u16 * a + 127) / 255) as u8;
            }
        }
        img = image::imageops::resize(
            &img,
            (img.width() * size / edge).max(1),
            (img.height() * size / edge).max(1),
            FilterType::Lanczos3,
        );
        for p in img.pixels_mut() {
            let a = p[3] as u16;
            if a > 0 {
                for v in &mut p.0[..3] {
                    *v = ((*v as u16 * 255 / a).min(255)) as u8;
                }
            }
        }
    }
    img.save_with_format(out, ImageFormat::Png)?;
    Ok(())
}
fn extension(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
fn is_audio(ext: &str) -> bool {
    matches!(
        ext,
        "mp3" | "flac" | "ogg" | "opus" | "m4a" | "wav" | "oga" | "aac"
    )
}
fn is_video(ext: &str) -> bool {
    matches!(
        ext,
        "mov" | "mp4" | "m4v" | "avi" | "mkv" | "webm" | "wmv" | "ogv" | "mpg" | "mpeg"
    )
}
fn capture(cmd: &mut Command, max: usize) -> Result<Vec<u8>> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // Limit decoders independently of the file manager. Stop them if the job is cancelled.
    unsafe {
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            libc::alarm(6);
            let lim = libc::rlimit {
                rlim_cur: 1536 << 20,
                rlim_max: 1536 << 20,
            };
            if libc::setrlimit(libc::RLIMIT_AS, &lim) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = cmd.spawn()?;
    let mut buf = Vec::new();
    let res = child
        .stdout
        .take()
        .unwrap()
        .take(max as u64 + 1)
        .read_to_end(&mut buf);
    if res.is_err() || buf.len() > max {
        let _ = child.kill();
    }
    let ok = child.wait()?.success();
    res?;
    ensure!(ok && !buf.is_empty() && buf.len() <= max, "decoder failed");
    Ok(buf)
}
fn kde(path: &Path, plugin: &str, size: u32) -> Result<RgbaImage> {
    let helper = env::current_exe()?.with_file_name("violet-kde-preview");
    let bytes = capture(
        Command::new(helper)
            .arg(path)
            .arg(size.to_string())
            .arg(plugin),
        4 << 20,
    )?;
    Ok(image::load_from_memory_with_format(&bytes, ImageFormat::Png)?.into_rgba8())
}
fn media(tool: &str, path: &Path) -> Result<Command> {
    // Pin the demuxer. Never auto-detect playlists or follow network URLs.
    let format = match extension(path).as_str() {
        "mp3" => "mp3",
        "flac" => "flac",
        "ogg" | "oga" | "opus" | "ogv" => "ogg",
        "aac" => "aac",
        "wav" => "wav",
        "mov" | "m4a" | "m4v" | "mp4" => "mov",
        "avi" => "avi",
        "mkv" | "webm" => "matroska",
        "wmv" => "asf",
        "mpg" | "mpeg" => "mpeg",
        "png" => "png_pipe",
        "jpg" | "jpeg" => "jpeg_pipe",
        "webp" => "webp_pipe",
        _ => bail!("unsupported media"),
    };
    let mut cmd = Command::new(tool);
    cmd.args([
        "-v",
        "error",
        "-protocol_whitelist",
        "file",
        "-threads",
        "1",
        "-f",
        format,
    ]);
    Ok(cmd)
}
fn frame(path: &Path, seek: f64, w: u32, h: u32) -> Result<RgbaImage> {
    let ext = extension(path);
    let plugin = match ext.as_str() {
        "jpg" | "jpeg" => "jpegthumbnail",
        "webp" | "png" => "imagethumbnail",
        _ if is_audio(&ext) => "audiothumbnail",
        _ => "ffmpegthumbs",
    };
    if (seek == 0. || w > 200)
        && let Ok(preview) = kde(path, plugin, w.max(h))
    {
        return Ok(image::DynamicImage::from(preview)
            .resize_to_fill(w, h, FilterType::Lanczos3)
            .into_rgba8());
    }
    let mut cmd = media("/usr/bin/ffmpeg", path)?;
    if seek > 0. {
        cmd.args(["-ss", &format!("{seek:.3}")]);
    }
    let filter =
        format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},setsar=1");
    let bytes = capture(
        cmd.arg("-i").arg(path).args([
            "-filter_threads",
            "1",
            "-an",
            "-frames:v",
            "1",
            "-vf",
            &filter,
            "-threads",
            "1",
            "-pix_fmt",
            "rgba",
            "-f",
            "rawvideo",
            "pipe:1",
        ]),
        (w * h * 4) as usize,
    )?;
    RgbaImage::from_raw(w, h, bytes).context("incomplete frame")
}
fn regular(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}
