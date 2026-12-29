use anyhow::{Context, Result};
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [op, theme, name] if op == "lookup" => println!(
            "{}",
            live_icons::find(theme, &[name])
                .context("model not found")?
                .display()
        ),
        [op, theme, name, file] if op == "install" => {
            let src = std::path::Path::new(file);
            live_icons::read(src)?;
            let dest = live_icons::destination(theme, name)?;
            std::fs::create_dir_all(dest.parent().unwrap())?;
            let tmp = dest.with_extension(format!("{}.tmp", std::process::id()));
            let mut out = std::fs::File::create_new(&tmp)?;
            std::io::copy(&mut std::fs::File::open(src)?, &mut out)?;
            std::fs::rename(tmp, &dest)?;
            println!("{}", dest.display());
        }
        [op, path] if op == "check" => {
            let mesh = live_icons::read(path.as_ref())?;
            println!(
                "{} triangles",
                mesh.iter().map(|m| m.indices.len() / 3).sum::<usize>()
            );
        }
        _ => anyhow::bail!(
            "live-icon install THEME NAME FILE.glb | lookup THEME NAME | check FILE.glb"
        ),
    }
    Ok(())
}
