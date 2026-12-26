//! Turn cover art into the accent colour Spotify uses behind playlist, album and
//! artist headers.
//!
//! Spotify itself extracts a palette from the artwork; we do the same thing with
//! a tiny bit of math: average the colourful, mid-bright pixels of a downsampled
//! cover, then push the result towards something usable as a background.

use eframe::egui::Color32;

/// Average colour of an encoded image (JPEG/PNG), biased towards saturated pixels.
pub fn dominant(bytes: &[u8]) -> Option<Color32> {
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return None;
    }

    let step_x = (width / 24).max(1) as usize;
    let step_y = (height / 24).max(1) as usize;

    let mut sum = [0.0_f64; 3];
    let mut weight_total = 0.0_f64;

    for y in (0..height).step_by(step_y) {
        for x in (0..width).step_by(step_x) {
            let pixel = image.get_pixel(x, y).0;
            if pixel[3] < 8 {
                continue;
            }
            let rgb = [
                pixel[0] as f64,
                pixel[1] as f64,
                pixel[2] as f64,
            ];
            let max = rgb[0].max(rgb[1]).max(rgb[2]);
            let min = rgb[0].min(rgb[1]).min(rgb[2]);
            let brightness = max / 255.0;
            let saturation = if max <= 1.0 { 0.0 } else { (max - min) / max };

            // Colourful pixels make a nicer gradient than black/white ones.
            let mut weight = 1.0 + saturation * 3.0;
            if brightness < 0.08 || brightness > 0.97 {
                weight *= 0.2;
            }

            sum[0] += rgb[0] * weight;
            sum[1] += rgb[1] * weight;
            sum[2] += rgb[2] * weight;
            weight_total += weight;
        }
    }

    if weight_total <= 0.0 {
        return None;
    }

    Some(saturate(
        (sum[0] / weight_total) as f32,
        (sum[1] / weight_total) as f32,
        (sum[2] / weight_total) as f32,
    ))
}

/// Push a colour away from grey so the gradient actually reads as "Spotify".
fn saturate(red: f32, green: f32, blue: f32) -> Color32 {
    let luma = 0.299 * red + 0.587 * green + 0.114 * blue;
    let push = 1.55;
    let darken = 0.72;
    let map = |channel: f32| -> u8 { (luma + (channel - luma) * push).clamp(0.0, 255.0) as u8 };

    Color32::from_rgb(
        (map(red) as f32 * darken) as u8,
        (map(green) as f32 * darken) as u8,
        (map(blue) as f32 * darken) as u8,
    )
}

/// A deterministic stand-in colour for entities without artwork (demo mode).
pub fn fallback(seed: &str) -> Color32 {
    let (top, _) = crate::demo::cover_colors(seed);
    saturate(top.r() as f32, top.g() as f32, top.b() as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grey_stays_grey_and_saturated_colours_get_stronger() {
        let grey = saturate(128.0, 128.0, 128.0);
        assert_eq!(grey.r(), grey.g());
        assert_eq!(grey.g(), grey.b());

        let red = saturate(200.0, 60.0, 60.0);
        assert!(red.r() > red.g());
        assert!(red.g() == red.b());
    }

    #[test]
    fn fallback_is_stable_per_seed() {
        assert_eq!(fallback("Coding Flow"), fallback("Coding Flow"));
        assert_ne!(fallback("Coding Flow"), fallback("Night Drive"));
    }

    #[test]
    fn broken_image_data_is_ignored() {
        assert!(dominant(b"definitely not an image").is_none());
    }
}
