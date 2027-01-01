use crate::math::{ease, index, mix, whole};

pub type Rgb = [f32; 3];

const LUMA: Rgb = [0.2126, 0.7152, 0.0722];
const PASSES: usize = 3;

#[derive(Clone, Copy)]
pub struct Picture<'a> {
    pub width: u32,
    pub height: u32,
    pub rgba: &'a [u8],
}

#[derive(Clone)]
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Rgb>,
}

impl Picture<'_> {
    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0 || self.rgba.is_empty()
    }

    fn at(&self, x: usize, y: usize) -> Rgb {
        let start = (y * self.width as usize + x) * 4;
        self.rgba.get(start..start + 3).map_or([0.0; 3], |pixel| {
            [pixel[0], pixel[1], pixel[2]].map(f32::from)
        })
    }

    pub fn sample(&self, x: f32, y: f32) -> Rgb {
        let (width, height) = (self.width as usize, self.height as usize);
        bilinear(x, y, width, height, |x, y| self.at(x, y))
    }
}

pub fn bilinear(
    x: f32,
    y: f32,
    width: usize,
    height: usize,
    at: impl Fn(usize, usize) -> Rgb,
) -> Rgb {
    let (x, y) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
    let (left, top) = (
        index(x).min(width.saturating_sub(1)),
        index(y).min(height.saturating_sub(1)),
    );
    let (right, bottom) = (
        (left + 1).min(width.saturating_sub(1)),
        (top + 1).min(height.saturating_sub(1)),
    );
    let (across, down) = (
        (x - whole(left)).clamp(0.0, 1.0),
        (y - whole(top)).clamp(0.0, 1.0),
    );
    mix(
        mix(at(left, top), at(right, top), across),
        mix(at(left, bottom), at(right, bottom), across),
        down,
    )
}

impl Canvas {
    pub fn paint(width: usize, height: usize, color: impl Fn(f32, f32) -> Rgb) -> Self {
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                pixels.push(color(whole(x) + 0.5, whole(y) + 0.5));
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    pub fn covered(width: usize, height: usize, picture: Picture<'_>) -> Self {
        let fit = Fit::cover(whole(width), whole(height), picture);
        let taps = index((fit.ratio / 2.0).ceil()).clamp(1, 8);
        let share = 1.0 / whole(taps);
        Self::paint(width, height, |x, y| {
            let mut total = [0.0; 3];
            for down in 0..taps {
                for across in 0..taps {
                    let (left, top) = fit.place(
                        x - 0.5 + (whole(across) + 0.5) * share,
                        y - 0.5 + (whole(down) + 0.5) * share,
                    );
                    let color = picture.sample(left, top);
                    for (sum, channel) in total.iter_mut().zip(color) {
                        *sum += channel;
                    }
                }
            }
            total.map(|sum| sum * share * share)
        })
    }

    pub fn sample(&self, x: f32, y: f32) -> Rgb {
        bilinear(x, y, self.width, self.height, |x, y| {
            self.pixels
                .get(y * self.width + x)
                .copied()
                .unwrap_or_default()
        })
    }

    pub fn saturate(&mut self, percent: u16) {
        if percent == 100 {
            return;
        }
        for pixel in &mut self.pixels {
            *pixel = saturated(*pixel, percent);
        }
    }

    pub fn veil(&mut self, color: Rgb, share: f32) {
        if share > 0.0 {
            for pixel in &mut self.pixels {
                *pixel = mix(*pixel, color, share);
            }
        }
    }

    pub fn darken_edges(&mut self, strength: f32) {
        if strength <= 0.0 {
            return;
        }
        let (across, down) = (whole(self.width) / 2.0, whole(self.height) / 2.0);
        for (place, pixel) in self.pixels.iter_mut().enumerate() {
            let x = (whole(place % self.width) + 0.5 - across) / across;
            let y = (whole(place / self.width) + 0.5 - down) / down;
            let share = strength * ease((x.hypot(y) - 0.45) / 0.95);
            *pixel = mix(*pixel, [0.0; 3], share);
        }
    }

    pub fn blur(&mut self, radius: f32) {
        let radius = index((radius / 1.7).round());
        if radius == 0 {
            return;
        }
        let mut other = vec![[0.0; 3]; self.pixels.len()];
        for _ in 0..PASSES {
            sweep(&self.pixels, &mut other, self.width, radius);
            transpose(&other, &mut self.pixels, self.width);
            sweep(&self.pixels, &mut other, self.height, radius);
            transpose(&other, &mut self.pixels, self.height);
        }
    }
}

pub fn saturated(color: Rgb, percent: u16) -> Rgb {
    if percent == 100 {
        return color;
    }
    let (grey, amount) = (luma(color), f32::from(percent) / 100.0);
    color.map(|channel| (grey + (channel - grey) * amount).clamp(0.0, 255.0))
}

fn sweep(from: &[Rgb], to: &mut [Rgb], width: usize, radius: usize) {
    let share = 1.0 / whole(2 * radius + 1);
    for (source, target) in from.chunks_exact(width).zip(to.chunks_exact_mut(width)) {
        let last = width - 1;
        let at = |x: usize| source.get(x.min(last)).copied().unwrap_or_default();
        let mut total = at(0).map(|channel| channel * whole(radius + 1));
        for x in 1..=radius {
            add(&mut total, at(x), 1.0);
        }
        for (x, pixel) in target.iter_mut().enumerate() {
            *pixel = total.map(|sum| sum * share);
            add(&mut total, at(x + radius + 1), 1.0);
            add(&mut total, at(x.saturating_sub(radius)), -1.0);
        }
    }
}

fn transpose(from: &[Rgb], to: &mut [Rgb], width: usize) {
    let height = from.len() / width;
    for (y, row) in from.chunks_exact(width).enumerate() {
        for (x, pixel) in row.iter().enumerate() {
            if let Some(target) = to.get_mut(x * height + y) {
                *target = *pixel;
            }
        }
    }
}

fn add(total: &mut Rgb, color: Rgb, sign: f32) {
    for (sum, channel) in total.iter_mut().zip(color) {
        *sum += channel * sign;
    }
}

pub fn luma(color: Rgb) -> f32 {
    color
        .iter()
        .zip(LUMA)
        .map(|(channel, weight)| channel * weight)
        .sum()
}

#[derive(Clone, Copy)]
pub struct Fit {
    pub ratio: f32,
    left: f32,
    top: f32,
}

impl Fit {
    #[allow(clippy::cast_precision_loss)]
    pub fn cover(width: f32, height: f32, picture: Picture<'_>) -> Self {
        let (own_width, own_height) = (picture.width as f32, picture.height as f32);
        let ratio = (own_width / width).min(own_height / height);
        Self {
            ratio,
            left: (own_width - width * ratio) / 2.0,
            top: (own_height - height * ratio) / 2.0,
        }
    }

    pub fn place(self, x: f32, y: f32) -> (f32, f32) {
        (self.left + x * self.ratio, self.top + y * self.ratio)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blur_keeps_the_light_and_spreads_it() {
        let mut canvas = Canvas::paint(40, 20, |x, _| if x < 20.0 { [0.0; 3] } else { [200.0; 3] });
        canvas.blur(6.0);
        let level = |x: f32| canvas.sample(x, 10.0)[0];
        assert!(level(1.0) < 5.0);
        assert!((level(20.0) - 100.0).abs() < 8.0);
        assert!(level(39.0) > 195.0);
    }

    #[test]
    fn a_picture_fills_the_window_from_its_centre() {
        let rgba: Vec<u8> = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]].concat();
        let picture = Picture {
            width: 3,
            height: 1,
            rgba: &rgba,
        };
        let canvas = Canvas::covered(4, 4, picture);
        assert!(canvas.pixels.iter().all(|pixel| pixel[1] > 100.0));
    }

    #[test]
    fn saturation_can_remove_colours() {
        let mut canvas = Canvas::paint(1, 1, |_, _| [255.0, 0.0, 0.0]);
        canvas.saturate(0);
        assert!((canvas.pixels[0][0] - canvas.pixels[0][2]).abs() < 0.01);
    }
}
