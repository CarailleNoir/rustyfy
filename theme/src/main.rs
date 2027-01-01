use std::collections::{BTreeMap, HashSet};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rustyfy_theme::{Catalogue, Theme, guide, reference};

const INDEX: &str = "index.json";
const GUIDE: &str = "GUIDE.md";
const SCHEMA: &str = "theme.schema.json";

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let action = arguments.next().unwrap_or_default();
    let folder = PathBuf::from(arguments.next().unwrap_or_else(|| "themes".to_owned()));
    let outcome = match action.as_str() {
        "check" if folder.is_file() => examine(&folder).map(drop),
        "check" => collect(&folder).and_then(|_| check_documents(&folder)),
        "guide" => write_documents(&folder),
        "index" => collect(&folder).and_then(|catalogue| write_index(&folder, &catalogue)),
        _ => Err(
            "usage : rustyfy-theme check [dossier ou fichier] | index [dossier] | guide [dossier]"
                .into(),
        ),
    };
    match outcome {
        Ok(()) => {
            println!("Tout est en ordre.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn collect(folder: &Path) -> Result<Catalogue, Box<dyn Error>> {
    let mut sources = BTreeMap::new();
    let catalogue = Catalogue {
        official: read(&folder.join("official"), &mut sources)?,
        community: read(&folder.join("community"), &mut sources)?,
        sources,
    };
    let mut known = HashSet::new();
    for theme in catalogue.official.iter().chain(&catalogue.community) {
        if !known.insert(theme.slug()) {
            return Err(format!("deux thèmes s’appellent « {} »", theme.name.as_str()).into());
        }
    }
    Ok(catalogue)
}

fn read(
    folder: &Path,
    sources: &mut BTreeMap<String, String>,
) -> Result<Vec<Theme>, Box<dyn Error>> {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    files.sort();
    let mut themes = Vec::with_capacity(files.len());
    let mut faults = Vec::new();
    for file in files {
        if file.file_name().is_some_and(|name| name == ".gitkeep") {
            continue;
        }
        match examine(&file) {
            Ok((theme, source)) => {
                if is_told(&source) {
                    sources.insert(theme.slug(), source);
                }
                themes.push(theme);
            }
            Err(fault) => faults.push(fault.to_string()),
        }
    }
    if faults.is_empty() {
        Ok(themes)
    } else {
        Err(faults.join("\n").into())
    }
}

fn is_told(source: &str) -> bool {
    ["//", "/*", "\"vars\""]
        .iter()
        .any(|mark| source.contains(mark))
}

fn examine(file: &Path) -> Result<(Theme, String), Box<dyn Error>> {
    let named = |error: String| format!("{} : {error}", file.display());
    if !fs::symlink_metadata(file)?.is_file() {
        return Err(named("ce n’est pas un fichier".to_owned()).into());
    }
    let content = fs::read_to_string(file)?;
    let theme = Theme::parse(&content).map_err(|error| named(error.to_string()))?;
    theme.review().map_err(|error| named(error.to_string()))?;
    let expected = format!("{}.json", theme.slug());
    if file
        .file_name()
        .is_none_or(|name| name != expected.as_str())
    {
        return Err(named(format!("le fichier doit s’appeler {expected}")).into());
    }
    Ok((theme, content))
}

fn write_index(folder: &Path, catalogue: &Catalogue) -> Result<(), Box<dyn Error>> {
    let mut text = serde_json::to_string_pretty(catalogue)?;
    text.push('\n');
    fs::write(folder.join(INDEX), text)?;
    Ok(())
}

fn documents() -> Result<[(&'static str, String); 2], Box<dyn Error>> {
    let schema = serde_json::to_string_pretty(&reference::schema())? + "\n";
    Ok([(GUIDE, guide::page()), (SCHEMA, schema)])
}

fn write_documents(folder: &Path) -> Result<(), Box<dyn Error>> {
    for (name, content) in documents()? {
        fs::write(folder.join(name), content)?;
    }
    Ok(())
}

fn check_documents(folder: &Path) -> Result<(), Box<dyn Error>> {
    for (name, content) in documents()? {
        let written = fs::read_to_string(folder.join(name))?.replace("\r\n", "\n");
        if written != content {
            return Err(format!("{name} n’est plus à jour, lance : rustyfy-theme guide").into());
        }
    }
    Ok(())
}
