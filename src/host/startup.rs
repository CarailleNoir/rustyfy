use super::registry;

pub const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "Rustyfy";

pub fn starts_with_session() -> bool {
    registry::read(KEY, NAME).is_some()
}

pub fn set_startup(enabled: bool) {
    if !enabled {
        registry::remove(KEY, NAME);
    } else if let Ok(executable) = std::env::current_exe() {
        registry::write(KEY, NAME, &format!("\"{}\"", executable.display()));
    }
}
