//! Place a glyph on the same pixel grid as every other glyph in the frame.
//! For 1800 -> 1920 the extra column occurs once per 15 panel columns. Starting
//! that sequence over on every character blurs stems at different positions.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Axis {
    signal: i64,
    panel: i64,
}

impl Axis {
    pub(super) fn new(signal: u32, panel: u32) -> Self {
        debug_assert!(signal >= panel && panel > 0);
        Self {
            signal: signal.into(),
            panel: panel.into(),
        }
    }

    /// Return the whole signal pixel and the fractional remainder of the panel
    /// origin. The latter is part of the glyph cache key, independent of DPI.
    pub(super) fn align(self, position: f32, start: f32, dpr: f32) -> (f32, u32) {
        let pixel =
            ((position - start) * dpr * self.panel as f32 / self.signal as f32).round() as i64;
        let scaled = pixel * self.signal;
        let origin = (start * dpr).round() + scaled.div_euclid(self.panel) as f32;
        (origin / dpr, scaled.rem_euclid(self.panel) as u32)
    }

    /// Raster bounds are relative to the baseline and may have negative bearings.
    /// Map both edges independently so adjacent strokes always meet exactly.
    pub(super) fn samples(self, phase: u32, bearing: i32, len: u32) -> (f32, Vec<u32>) {
        let edge = |pixel: u32| {
            ((i64::from(bearing) + i64::from(pixel)) * self.signal
                + i64::from(phase)
                + self.panel / 2)
                .div_euclid(self.panel)
        };
        let first = edge(0);
        let mut indices = Vec::with_capacity((edge(len) - first) as usize);
        for i in 0..len {
            indices.resize((edge(i + 1) - first) as usize, i);
        }
        (first as f32, indices)
    }

    /// Predict how a triangle downsampler mixes a panel pixel with its two
    /// neighbours. Coefficients vary with the absolute phase on the signal.
    pub(super) fn weights(self, phase: u32, bearing: i32, len: u32) -> Vec<[f32; 2]> {
        let scale = self.signal as f64 / self.panel as f64;
        let offset = f64::from(phase) / self.panel as f64;
        (0..len)
            .map(|i| {
                let center = (f64::from(i) + f64::from(bearing) + 0.5) * scale + offset;
                let mut parts = [0.; 3];
                for n in (center - scale).floor() as i64..(center + scale).ceil() as i64 {
                    let delta = (n as f64 + 0.5 - center) / scale;
                    let slot = if delta <= -0.5 {
                        0
                    } else if delta > 0.5 {
                        2
                    } else {
                        1
                    };
                    parts[slot] += (1. - delta.abs()).max(0.);
                }
                [(parts[0] / parts[1]) as f32, (parts[2] / parts[1]) as f32]
            })
            .collect()
    }
}

/// Compensate partially covered pixels only, preserving empty background,
/// solid strokes and the glyph's exact silhouette. The controller's actual
/// filter is unknown, so bound the change on each axis.
pub(super) fn compensate(mask: &mut image::GrayImage, cols: &[[f32; 2]], rows: &[[f32; 2]]) {
    let width = cols.len();
    let mut tmp = mask.as_raw().clone();
    let correct = |center: u8, prev: u8, next: u8, [a, b]: [f32; 2]| {
        let v = f32::from(center);
        let delta = (v - f32::from(prev)) * a + (v - f32::from(next)) * b;
        (v + delta.clamp(-80., 80.)).round().clamp(0., 255.) as u8
    };
    for (i, (&pixel, out)) in mask.as_raw().iter().zip(&mut tmp).enumerate() {
        if pixel == 0 || pixel == 255 {
            continue;
        }
        let x = i % width;
        let left = if x == 0 { 0 } else { mask.as_raw()[i - 1] };
        let right = if x + 1 == width {
            0
        } else {
            mask.as_raw()[i + 1]
        };
        *out = correct(pixel, left, right, cols[x]);
    }
    for (i, (&pixel, out)) in tmp.iter().zip(mask.as_mut().iter_mut()).enumerate() {
        if pixel == 0 || pixel == 255 {
            *out = pixel;
            continue;
        }
        let above = if i < width { 0 } else { tmp[i - width] };
        let below = tmp.get(i + width).copied().unwrap_or(0);
        *out = correct(pixel, above, below, rows[i / width]);
    }
}

/// Fractional stroke dilation/erosion in panel pixels. Keep advances and the
/// baseline fixed. Extra transparent cells allow growth past raster bounds.
pub(super) fn adjust_stroke(mask: &mut image::GrayImage, delta: f32) -> i32 {
    let grow = delta > 0.;
    let mut radius = delta.abs().min(4.);
    let pad = if grow { radius.ceil() as u32 } else { 0 };
    if pad > 0 {
        let mut padded = image::GrayImage::new(mask.width() + 2 * pad, mask.height() + 2 * pad);
        image::imageops::replace(&mut padded, mask, i64::from(pad), i64::from(pad));
        *mask = padded;
    }
    let stride = mask.width() as usize;
    let mut prev = mask.as_raw().clone();
    while radius > 0. {
        let t = radius.min(1.);
        prev.copy_from_slice(mask.as_raw());
        for (i, v) in mask.as_mut().iter_mut().enumerate() {
            if *v == if grow { 255 } else { 0 } {
                continue;
            }
            let x = i % stride;
            let cross = [
                if x > 0 { prev[i - 1] } else { 0 },
                if x + 1 < stride { prev[i + 1] } else { 0 },
                if i >= stride { prev[i - stride] } else { 0 },
                prev.get(i + stride).copied().unwrap_or(0),
            ];
            let edge = if grow {
                cross.into_iter().fold(*v, u8::max)
            } else {
                cross.into_iter().fold(*v, u8::min)
            };
            *v = (f32::from(*v) * (1. - t) + f32::from(edge) * t).round() as u8;
        }
        radius -= 1.;
    }
    pad as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intermediate_weights_change_stems_without_moving_their_center() {
        let regular = image::GrayImage::from_fn(7, 7, |x, y| {
            image::Luma([if (2..5).contains(&x) && (1..6).contains(&y) {
                255
            } else {
                0
            }])
        });
        let mut ink = Vec::new();
        for delta in [-0.35, 0., 0.35] {
            let mut mask = regular.clone();
            let pad = adjust_stroke(&mut mask, delta) as u32;
            assert_eq!(mask.width(), 7 + 2 * pad);
            assert_eq!(mask.get_pixel(3 + pad, 3 + pad)[0], 255);
            assert_eq!(mask, image::imageops::flip_horizontal(&mask));
            ink.push(mask.as_raw().iter().map(|v| u32::from(*v)).sum::<u32>());
        }
        assert!(ink[0] < ink[1] && ink[1] < ink[2]);
    }

    #[test]
    fn compensation_keeps_end_points_and_never_tints_the_background() {
        let original =
            image::GrayImage::from_raw(4, 2, vec![0, 76, 185, 255, 0, 56, 199, 255]).unwrap();
        for (a, b) in [(900, 900), (1080, 900), (1920, 1800), (2160, 1404)] {
            let axis = Axis::new(a, b);
            let mut m = original.clone();
            compensate(&mut m, &axis.weights(0, -2, 4), &axis.weights(0, -5, 2));
            for y in 0..2 {
                assert_eq!(m.get_pixel(0, y)[0], 0);
                assert_eq!(m.get_pixel(3, y)[0], 255);
            }
            if a == b {
                assert_eq!(m, original);
            }
        }
    }

    #[test]
    fn splitting_the_same_shape_into_glyphs_preserves_all_pixel_edges() {
        for (signal, panel) in [(1920, 1800), (1080, 900), (1280, 960), (800, 800)] {
            let axis = Axis::new(signal, panel);
            let (_, whole) = axis.samples(0, 0, panel);
            assert_eq!(whole.len(), signal as usize);
            for dpr in [1., 1.25, 1.5, 2.] {
                let start = 14. / dpr;
                for left in (0..panel - 35).step_by(7) {
                    // The raster starts three panel pixels before the glyph origin.
                    let origin = start + (left + 3) as f32 * signal as f32 / (panel as f32 * dpr);
                    let (position, phase) = axis.align(origin, start, dpr);
                    let (offset, part) = axis.samples(phase, -3, 35);
                    let begin = ((position - start) * dpr + offset).round() as usize;
                    assert_eq!(part.first(), Some(&0));
                    assert_eq!(part.last(), Some(&34));
                    for (i, pixel) in part.into_iter().enumerate() {
                        assert_eq!(whole[begin + i], left + pixel);
                    }
                }
            }
        }
    }
}
