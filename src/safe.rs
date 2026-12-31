use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

const DRAFT: &str = "part";
const DAMAGED: &str = "bad";

pub fn write(path: &Path, text: &str) -> io::Result<()> {
    let draft = path.with_extension(DRAFT);
    let mut file = File::create(&draft)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(draft, path)
}

pub fn set_aside(path: &Path) {
    let _ = fs::copy(path, path.with_extension(DAMAGED));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_replaced_whole() -> io::Result<()> {
        let folder = std::env::temp_dir().join(format!("rustyfy-safe-{}", std::process::id()));
        fs::create_dir_all(&folder)?;
        let path = folder.join("settings.json");
        write(&path, "un")?;
        write(&path, "deux")?;
        assert_eq!(fs::read_to_string(&path)?, "deux");
        assert_eq!(fs::read_dir(&folder)?.count(), 1);
        fs::remove_dir_all(folder)
    }
}
