use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const THEMES: &str = "themes/official";
const FIRST: [&str; 2] = ["spotify", "liquid-glass"];
const LAUNCHER: &str = "bridge/launcher.rs";
const LAUNCHER_OPTIONS: [&str; 15] = [
    "--edition=2024",
    "--crate-type=cdylib",
    "--target=x86_64-pc-windows-msvc",
    "-C",
    "panic=abort",
    "-C",
    "opt-level=s",
    "-C",
    "strip=symbols",
    "-C",
    "linker=rust-lld",
    "-C",
    "link-arg=/NODEFAULTLIB",
    LAUNCHER,
    "-o",
];

fn main() -> Result<(), Box<dyn Error>> {
    let style = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/app.slint", style)?;
    list_themes()?;
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        println!("cargo:rerun-if-changed=ui/icon.ico");
        winresource::WindowsResource::new()
            .set_icon("ui/icon.ico")
            .set("ProductName", "Rustyfy")
            .set("FileDescription", "Rustyfy")
            .compile()?;
    }
    if std::env::var("CARGO_CFG_TARGET_OS")? == "linux" {
        build_launcher()?;
    }
    Ok(())
}

fn build_launcher() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed={LAUNCHER}");
    let target = PathBuf::from(std::env::var("OUT_DIR")?).join("launcher.dll");
    let built = Command::new(std::env::var("RUSTC")?)
        .args(LAUNCHER_OPTIONS)
        .arg(target)
        .status()?;
    if built.success() {
        Ok(())
    } else {
        Err("the Windows launcher needs: rustup target add x86_64-pc-windows-msvc".into())
    }
}

fn list_themes() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed={THEMES}");
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let mut files: Vec<PathBuf> = fs::read_dir(root.join(THEMES))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    files.retain(|file| file.extension().is_some_and(|kind| kind == "json"));
    files.sort_by_key(|file| (rank(file), file.clone()));
    let lines: Vec<String> = files
        .iter()
        .map(|file| format!("include_str!({:?})", file.display().to_string()))
        .collect();
    let lines = lines.join(",");
    let target = PathBuf::from(std::env::var("OUT_DIR")?).join("official.rs");
    fs::write(target, format!("[{lines}]"))?;
    Ok(())
}

fn rank(file: &Path) -> usize {
    let name = file.file_stem().and_then(|name| name.to_str());
    FIRST
        .iter()
        .position(|first| Some(*first) == name)
        .unwrap_or(FIRST.len())
}
