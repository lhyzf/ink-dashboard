use crate::{
    config::Antialias,
    ui::geometry::{Projection, Rect},
};
use gpui::{Bounds, Window, fill, point, px, rgba, size};

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Frame,
    Horizontal,
    Vertical,
}

/// Snap the outer box once. All four inward strokes use the same requested
/// *panel* thickness irrespective of the phase of their signal coordinates.
fn strips(
    map: Projection,
    dpr: f32,
    r: Rect,
    width: f32,
    kind: Kind,
    aa: Antialias,
    mut emit: impl FnMut([i32; 4], u8),
) {
    let b = map.pixels(r, dpr);
    let snap = |p: gpui::Pixels| (f32::from(p) * dpr).round() as i32;
    let (x, y, w, h) = (
        snap(b.left()),
        snap(b.top()),
        snap(b.size.width),
        snap(b.size.height),
    );
    let grid = map.panel_grid.unwrap_or(map.sx.min(map.sy) * dpr);
    let stroke = |scale: f32, limit: i32| {
        let value = (width * scale * dpr / grid).clamp(1., limit.max(1) as f32);
        if aa == Antialias::Mono {
            (value.round() as i32, 0)
        } else {
            (value.floor() as i32, (value.fract() * 255.).round() as u8)
        }
    };
    let frame = matches!(kind, Kind::Frame);
    let (vx, ax) = stroke(map.sx, if frame { w / 2 } else { i32::MAX });
    let (vy, ay) = stroke(map.sy, if frame { h / 2 } else { i32::MAX });
    // At nonintegral scale e.g. 2 panel px -> 2.4 signal rows, leave a
    // fractional inner row. Paint solid runs last so corners stay opaque.
    if ax > 0 && !matches!(kind, Kind::Horizontal) {
        emit([x + vx, y, 1, h], ax);
        if frame {
            emit([x + w - vx - 1, y, 1, h], ax);
        }
    }
    if ay > 0 && !matches!(kind, Kind::Vertical) {
        emit([x, y + vy, w, 1], ay);
        if frame {
            emit([x, y + h - vy - 1, w, 1], ay);
        }
    }
    if !matches!(kind, Kind::Horizontal) {
        emit([x, y, vx, h], 255);
        if frame {
            emit([x + w - vx, y, vx, h], 255);
        }
    }
    if !matches!(kind, Kind::Vertical) {
        emit([x, y, w, vy], 255);
        if frame {
            emit([x, y + h - vy, w, vy], 255);
        }
    }
}

pub(super) fn draw(
    window: &mut Window,
    map: Projection,
    dpr: f32,
    r: Rect,
    width: f32,
    kind: Kind,
    aa: Antialias,
) {
    strips(map, dpr, r, width, kind, aa, |[x, y, w, h], coverage| {
        let p = |v: i32| px(v as f32 / dpr);
        let bounds = Bounds::new(point(p(x), p(y)), size(p(w), p(h)));
        window.paint_quad(fill(bounds, rgba(u32::from(coverage))));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Mapping, ui::geometry::rect};

    #[test]
    fn opposite_edges_match_for_all_pixel_phases_and_dpi() {
        for dpr in [1., 1.25, 1.5, 2.] {
            let map = Projection::new(1920. / dpr, 1080. / dpr, Mapping::Corrected, 2.)
                .with_panel(1800, 900, dpr);
            for width in 1..=4 {
                for i in 0..150 {
                    let area = rect(i as f32 * 0.71, i as f32 * 0.27, 137.33, 54.2);
                    for aa in [Antialias::Gray, Antialias::Contrast, Antialias::Mono] {
                        let mut edges = Vec::new();
                        strips(map, dpr, area, width as f32, Kind::Frame, aa, |r, a| {
                            edges.push((r, a))
                        });
                        let (mut x, mut y) = (0., 0.);
                        for pair in edges.as_chunks::<2>().0 {
                            let ([_, _, w, h], alpha) = pair[0];
                            assert_eq!(&pair[1].0[2..], &[w, h]);
                            assert_eq!(pair[1].1, alpha);
                            if w < h {
                                x += w as f32 * alpha as f32 / 255.;
                            } else {
                                y += h as f32 * alpha as f32 / 255.;
                            }
                        }
                        let tolerance = if aa == Antialias::Mono { 0.5 } else { 0.003 };
                        assert!((x * 1800. / 1920. - width as f32).abs() < tolerance);
                        assert!((y * 900. / 1080. - width as f32).abs() < tolerance);
                    }
                }
            }
        }
    }
}
