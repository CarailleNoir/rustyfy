use std::fs;
use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
const ENTRY: &str = "Library/LaunchAgents/rustyfy.plist";
#[cfg(not(target_os = "macos"))]
const ENTRY: &str = ".config/autostart/rustyfy.desktop";

pub fn starts_with_session() -> bool {
    entry().is_some_and(|entry| entry.is_file())
}

pub fn set_startup(enabled: bool) {
    let Some(entry) = entry() else {
        return;
    };
    if !enabled {
        let _ = fs::remove_file(entry);
    } else if let (Some(folder), Ok(executable)) = (entry.parent(), std::env::current_exe()) {
        let _ = fs::create_dir_all(folder);
        let _ = fs::write(&entry, describe(&executable));
    }
}

fn entry() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(ENTRY))
}

#[cfg(target_os = "macos")]
fn describe(executable: &Path) -> String {
    let program = executable
        .display()
        .to_string()
        .replace('&', "&amp;")
        .replace('<', "&lt;");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\"><dict>\
         <key>Label</key><string>rustyfy</string>\
         <key>ProgramArguments</key><array><string>{program}</string></array>\
         <key>RunAtLoad</key><true/>\
         </dict></plist>\n"
    )
}

#[cfg(not(target_os = "macos"))]
fn describe(executable: &Path) -> String {
    let program = executable
        .display()
        .to_string()
        .replace('\\', "\\\\\\\\")
        .replace('"', "\\\\\"")
        .replace('%', "%%");
    format!("[Desktop Entry]\nType=Application\nName=Rustyfy\nExec=\"{program}\"\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_names_the_program() {
        assert!(describe(Path::new("/opt/my app/rustyfy")).contains("/opt/my app/rustyfy"));
    }
}
