use crate::canvas::Rgb;

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn index(value: f32) -> usize {
    value.max(0.0) as usize
}

#[allow(clippy::cast_precision_loss)]
pub fn whole(value: usize) -> f32 {
    value as f32
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn byte(value: f32) -> u8 {
    value.clamp(0.0, 255.0) as u8
}

pub fn mix(from: Rgb, to: Rgb, share: f32) -> Rgb {
    [
        from[0] + (to[0] - from[0]) * share,
        from[1] + (to[1] - from[1]) * share,
        from[2] + (to[2] - from[2]) * share,
    ]
}

pub fn ease(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

pub fn noise(x: usize, y: usize) -> f32 {
    let mut seed = u32::try_from((x * 374_761_393 + y * 668_265_263) & 0xffff_ffff).unwrap_or(0);
    seed = (seed ^ (seed >> 13)).wrapping_mul(1_274_126_177);
    seed ^= seed >> 16;
    f32::from(u16::try_from(seed & 0xffff).unwrap_or(0)) / 65_535.0
}
