mod curve;
mod filter;
mod headphones;
mod limiter;
mod number;
mod presets;
mod rack;
mod spectrum;

pub use curve::{BANDS, Bands, LARGEST_GAIN, Recipe, Tuning};
pub use filter::{Filter, Shape};
pub use headphones::{Correction, Headphone, catalogue, read_correction};
pub use presets::{PRESETS, Preset};
pub use rack::{Frame, Rack};
pub use spectrum::{Analyser, COLUMNS, WINDOW};

pub const LOWEST: f64 = 20.0;
pub const HIGHEST: f64 = 20_000.0;

pub fn place_of(frequency: f64) -> f64 {
    (frequency / LOWEST).log(HIGHEST / LOWEST)
}

pub fn frequency_at(place: f64) -> f64 {
    LOWEST * (HIGHEST / LOWEST).powf(place)
}
