#[allow(clippy::cast_precision_loss)]
pub fn real(count: usize) -> f64 {
    count as f64
}

#[allow(clippy::cast_possible_truncation)]
pub fn narrow(value: f64) -> f32 {
    value as f32
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn whole(value: f64) -> usize {
    value.max(0.0) as usize
}

pub fn gain(decibels: f64) -> f64 {
    10_f64.powf(decibels / 20.0)
}

pub fn decibels(gain: f64) -> f64 {
    20.0 * gain.max(1e-12).log10()
}
