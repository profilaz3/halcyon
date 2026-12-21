//! A small, deterministic sample of the part of the image a pane covers.
//! Only the clean wallpaper is read. No window contents or screen capture.
use crate::desktop::wallpaper::media::Pixels;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Light {
    rgb: [f32; 3],
    detail: f32,
}

impl Light {
    pub fn uniform(self, linear: bool) -> [f32; 4] {
        let [r, g, b] = self.rgb;
        if linear {
            let [r, g, b, _] = cosmic::iced::Color::from_rgb(r, g, b).into_linear();
            [r, g, b, self.detail]
        } else {
            [r, g, b, self.detail]
        }
    }
    pub fn measure(pixels: &Pixels, [left, top, width, height]: [f32; 4]) -> Self {
        if pixels.width == 0
            || pixels.height == 0
            || width <= 0.
            || height <= 0.
            || ![left, top, width, height].into_iter().all(f32::is_finite)
            || (pixels.width as usize)
                .checked_mul(pixels.height as usize)
                .is_none_or(|size| size > pixels.rgba.len() / 4)
        {
            return Self::default();
        }
        let right = (left + width).min(1.);
        let bottom = (top + height).min(1.);
        let left = left.max(0.);
        let top = top.max(0.);
        if right <= left || bottom <= top {
            return Self::default();
        }
        let mut rgb = [0.; 3];
        let (mut luma, mut square, mut total) = (0., 0., 0.);
        // Slightly staggered rows avoid repeatedly hitting the same detail
        // on striped imagery. Bilinear filtering keeps subpixel moves smooth.
        const COLUMNS: usize = 11;
        const ROWS: usize = 8;
        for row in 0..ROWS {
            let v = top + (bottom - top) * (row as f32 + 0.5) / ROWS as f32;
            for col in 0..COLUMNS {
                let u = left
                    + (right - left) * (col as f32 + if row % 2 == 0 { 0.3 } else { 0.7 })
                        / COLUMNS as f32;
                let [r, g, b] = bilinear(pixels, u, v);
                let value = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                let chroma = r.max(g).max(b) - r.min(g).min(b);
                let weight = 1. + 1.8 * chroma;
                total += weight;
                for (accum, value) in rgb.iter_mut().zip([r, g, b]) {
                    *accum += value * weight;
                }
                luma += value;
                square += value * value;
            }
        }
        let count = (COLUMNS * ROWS) as f32;
        let deviation = (square / count - (luma / count).powi(2)).max(0.).sqrt();
        Self {
            rgb: rgb.map(|v| (v / total).clamp(0., 1.)),
            detail: (deviation * 3.2).min(1.),
        }
    }
}

fn bilinear(p: &Pixels, u: f32, v: f32) -> [f32; 3] {
    fn axis(t: f32, n: u32) -> (usize, usize, f32) {
        let x = (t * n as f32 - 0.5).clamp(0., (n - 1) as f32);
        (x as usize, (x as usize + 1).min(n as usize - 1), x.fract())
    }
    let (x, right, dx) = axis(u, p.width);
    let (y, below, dy) = axis(v, p.height);
    let at = |x, y| 4 * (y * p.width as usize + x);
    let index = [at(x, y), at(right, y), at(x, below), at(right, below)];
    std::array::from_fn(|channel| {
        let [a, b, c, d] = index.map(|i| p.rgba[i + channel] as f32);
        let top = a + (b - a) * dx;
        (top + (c + (d - c) * dx - top) * dy) / 255.
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn position_size_and_local_detail_drive_the_measurement() {
        let pixels = Pixels {
            width: 200,
            height: 100,
            rgba: (0..20000)
                .flat_map(|i| {
                    if i % 200 < 100 {
                        [8, 24, 70, 255]
                    } else {
                        [255, 200, 125, 255]
                    }
                })
                .collect(),
        };
        let a = Light::measure(&pixels, [0., 0., 0.5, 1.]);
        let b = Light::measure(&pixels, [0.5, 0., 0.5, 1.]);
        assert!(a.rgb[2] > a.rgb[0] && b.rgb[0] > b.rgb[2]);
        assert!(a.detail < 0.01 && b.detail < 0.01);
        let both = Light::measure(&pixels, [-0.25, -1., 1.8, 2.]);
        assert!(both.detail > 0.9);
        assert!(both.rgb[0] > a.rgb[0] && both.rgb[0] < b.rgb[0]);
        let moved = Light::measure(&pixels, [-0.249, -1., 1.799, 2.]);
        assert_eq!(both, moved);
        assert!(a.uniform(true)[0] < a.uniform(false)[0]);
    }
    #[test]
    fn partial_invalid_and_single_pixel_inputs_are_bounded() {
        let mut pixels = Pixels {
            width: 1,
            height: 1,
            rgba: vec![30, 75, 119, 255],
        };
        assert!((Light::measure(&pixels, [0., 0., 1., 1.]).rgb[1] - 75. / 255.).abs() < 0.001);
        assert_eq!(Light::measure(&pixels, [2., 0., 1., 2.]), Light::default());
        assert_eq!(
            Light::measure(&pixels, [0., f32::NAN, 1., 2.]),
            Light::default()
        );
        pixels.width = u32::MAX;
        assert_eq!(Light::measure(&pixels, [0., 0., 1., 1.]), Light::default());
    }
}
