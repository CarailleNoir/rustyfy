#![windows_subsystem = "windows"]

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    rustyfy::run()
}
