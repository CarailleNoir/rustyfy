use std::collections::HashSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rustyfy_theme::{Catalogue, Theme};

const INDEX: &str = "index.json";

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let action = arguments.next().unwrap_or_default();
    let folder = PathBuf::from(arguments.next().unwrap_or_else(|| "themes".to_owned()));
    let outcome = match action.as_str() {
        "check" => collect(&folder).map(drop),
        "index" => collect(&folder).and_then(|catalogue| write_index(&folder, &catalogue)),
        _ => Err("usage : rustyfy-theme check|index [dossier]".into()),
    };
    match outcome {
        Ok(()) => {
            println!("Tous les thèmes sont valides.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn collect(folder: &Path) -> Result<Catalogue, Box<dyn Error>> {
    let catalogue = Catalogue {
        official: read(&folder.join("official"))?,
        community: read(&folder.join("community"))?,
    };
    let mut known = HashSet::new();
    for theme in catalogue.official.iter().chain(&catalogue.community) {
        if !known.insert(theme.slug()) {
            return Err(format!("deux thèmes s’appellent « {} »", theme.name.as_str()).into());
        }
    }
    Ok(catalogue)
}

fn read(folder: &Path) -> Result<Vec<Theme>, Box<dyn Error>> {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    files.sort();
    let mut themes = Vec::with_capacity(files.len());
    for file in files {
        let named = |error: String| format!("{} : {error}", file.display());
        if file.file_name().is_some_and(|name| name == ".gitkeep") {
            continue;
        }
        let content = fs::symlink_metadata(&file)?
            .is_file()
            .then(|| fs::read_to_string(&file))
            .ok_or_else(|| named("ce n’est pas un fichier".to_owned()))??;
        let theme = Theme::parse(&content).map_err(|error| named(error.to_string()))?;
        theme.review().map_err(|error| named(error.to_string()))?;
        let expected = format!("{}.json", theme.slug());
        if file
            .file_name()
            .is_none_or(|name| name != expected.as_str())
        {
            return Err(named(format!("le fichier doit s’appeler {expected}")).into());
        }
        themes.push(theme);
    }
    Ok(themes)
}

fn write_index(folder: &Path, catalogue: &Catalogue) -> Result<(), Box<dyn Error>> {
    let mut text = serde_json::to_string_pretty(catalogue)?;
    text.push('\n');
    fs::write(folder.join(INDEX), text)?;
    Ok(())
}
