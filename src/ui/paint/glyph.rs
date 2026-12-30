use super::{Align, Face, Label};
use crate::config::Antialias;
use crate::ui::geometry::Projection;
use gpui::{
    Bounds, ContentMask, Font, FontFeatures, FontWeight, PlatformTextSystem, RenderGlyphParams,
    RenderImage, TextRun, Window, font, point, px, rgb, size,
};
use image::{Frame, GrayImage, Rgba, RgbaImage, imageops};
use std::{collections::HashMap, sync::Arc};

mod grid;
use grid::Axis;

#[derive(PartialEq, Eq, Hash)]
struct Key {
    glyph: RenderGlyphParams,
    white: bool,
    aa: Antialias,
    stroke_bias: i8,
    phase: [u32; 2],
}

struct Tile {
    dx: f32,
    dy: f32,
    image: Arc<RenderImage>,
}

/// Use GPUI's platform font matching, shaping and rasterizer for both native and corrected output.
/// Keep the mapped glyphs, not a scaled bitmap of the entire dashboard, in GPUI's atlas.
pub struct GlyphCache {
    system: Arc<dyn PlatformTextSystem>,
    tiles: HashMap<Key, Option<Tile>>,
    grid: Option<[Axis; 2]>,
    stretch: f32,
    dpr: f32,
    font_scale: f32,
    zoom: f32,
    digits: Font,
}

impl GlyphCache {
    pub fn new(system: Arc<dyn PlatformTextSystem>) -> Self {
        let mut digits = font(".SystemUIFont");
        digits.features = FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]));
        Self {
            system,
            tiles: HashMap::new(),
            grid: None,
            stretch: 1.,
            dpr: 1.,
            font_scale: 1.,
            zoom: 1.,
            digits,
        }
    }

    pub fn begin_frame(&mut self, map: Projection, dpr: f32) {
        let stretch = map.sx / map.sy;
        let grid = map.panel_size().and_then(|(w, h)| {
            let (sw, sh) = map.signal_size(dpr);
            (sw >= w && sh >= h).then(|| [Axis::new(sw, w), Axis::new(sh, h)])
        });
        // Shape at the same logical size as 1:1 panel output so hinted advances
        // and line metrics stay stable when the signal is pre-scaled.
        let (zoom, font_scale) = if let (Some(_), Some(scale)) = (grid, map.panel_grid) {
            (scale / dpr, dpr)
        } else {
            (map.sy, map.font_scale(dpr))
        };
        if self.grid != grid
            || self.stretch != stretch
            || self.dpr != dpr
            || self.font_scale != font_scale
            || self.zoom != zoom
            || self.tiles.len() > 1024
        {
            self.tiles.clear();
        }
        self.grid = grid;
        self.stretch = stretch;
        self.dpr = dpr;
        self.font_scale = font_scale;
        self.zoom = zoom;
    }

    pub fn draw_label(&mut self, label: Label, map: Projection, window: &mut Window) {
        let bounds = map.bounds(label.area);
        let white = matches!(label.face, Face::Reverse);
        let mut face = match label.face {
            Face::Digits => self.digits.clone(),
            _ => font(".SystemUIFont"),
        };
        let weight = if matches!(label.face, Face::Bold) {
            match label.weight {
                300 | 350 => 400,
                400 => 500,
                500 => 600,
                _ => 700,
            }
        } else {
            label.weight
        };
        // Many system families resolve 400 and 500 (or 600 and 700) to
        // the same face. Apply the intermediate steps to coverage instead.
        let (native, stroke_bias) = match weight {
            350 => (400, -8),
            500 => (400, 8),
            600 => (700, -10),
            n => (n, 0),
        };
        face.weight = FontWeight(native as f32);
        let color = rgb(if white { 0xffffff } else { 0 }).into();
        let text_system = window.text_system().clone();
        let shape = |text: &str, font_size| {
            let run = TextRun {
                len: text.len(),
                font: face.clone(),
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            text_system.layout_line(text, px(font_size), &[run], None)
        };
        let text = label.text.replace(['\r', '\n', '\t'], " ");
        let (horizontal, vertical) = (map.sx / self.zoom, map.sy / self.zoom);
        let font_size = (label.font_size * self.zoom).max(1.);
        let available = f32::from(bounds.size.width) / horizontal;
        let mut line = shape(&text, font_size);
        if f32::from(line.width) > available {
            let ratio = available / f32::from(line.width);
            let minimum = if matches!(label.face, Face::Digits) {
                0.35
            } else {
                0.76
            };
            let fitted = (font_size * ratio.max(minimum) * 0.99).max(1.);
            line = shape(&text, fitted);
            if f32::from(line.width) > available + 0.5 {
                let end = line
                    .index_for_x(px((available - fitted * 1.1).max(0.)))
                    .unwrap_or(0);
                let mut short = text.get(..end).unwrap_or("").trim_end().to_owned();
                short.push('…');
                line = shape(&short, fitted);
            }
        }
        let gap = f32::from(bounds.size.width) - f32::from(line.width) * horizontal;
        let x = f32::from(bounds.left())
            + match label.align {
                Align::Left => 0.,
                Align::Center => gap * 0.5,
                Align::Right => gap,
            };
        let baseline =
            f32::from(bounds.center().y + (line.ascent - line.descent) * (0.5 * vertical));
        let dpr = self.dpr;
        let snap = |v: f32| (v * dpr).round() / dpr;
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for run in &line.runs {
                for glyph in run.glyphs.iter() {
                    let left = x + f32::from(glyph.position.x) * horizontal;
                    let top = baseline + f32::from(glyph.position.y) * vertical;
                    let (left, top, phase) = if let Some([columns, rows]) = self.grid {
                        let (left, px) = columns.align(left, map.x(0.), dpr);
                        let (top, py) = rows.align(top, map.y(0.), dpr);
                        (left, top, [px, py])
                    } else {
                        (snap(left), snap(top), [0, 0])
                    };
                    let params = RenderGlyphParams {
                        font_id: run.font_id,
                        glyph_id: glyph.id,
                        font_size: line.font_size,
                        subpixel_variant: point(0, 0),
                        scale_factor: self.font_scale,
                        is_emoji: false,
                        subpixel_rendering: false,
                        dilation: 0,
                    };
                    let tile = self
                        .tiles
                        .entry(Key {
                            glyph: params,
                            white,
                            aa: label.aa,
                            stroke_bias,
                            phase,
                        })
                        .or_insert_with_key(|key| {
                            raster(self.system.as_ref(), key, self.stretch, dpr, self.grid)
                        });
                    if let Some(tile) = tile {
                        let dimensions = tile.image.size(0);
                        let area = Bounds::new(
                            point(px(left + tile.dx / dpr), px(top + tile.dy / dpr)),
                            size(
                                px(dimensions.width.0 as f32 / dpr),
                                px(dimensions.height.0 as f32 / dpr),
                            ),
                        );
                        let _ = window.paint_image(
                            area,
                            area,
                            Default::default(),
                            tile.image.clone(),
                            0,
                            false,
                        );
                    }
                }
            }
        });
    }
}

fn raster(
    system: &dyn PlatformTextSystem,
    key: &Key,
    stretch: f32,
    dpr: f32,
    grid: Option<[Axis; 2]>,
) -> Option<Tile> {
    let params = &key.glyph;
    let bounds = system.glyph_raster_bounds(params).ok()?;
    if bounds.is_empty() {
        return None;
    }
    let (size, data) = system.rasterize_glyph(params, bounds).ok()?;
    let mut mask = GrayImage::from_raw(size.width.0 as u32, size.height.0 as u32, data)?;
    let mut bearing = [bounds.origin.x.0, bounds.origin.y.0];
    if key.stroke_bias != 0 {
        let em = f32::from(params.font_size) * params.scale_factor;
        let pad = grid::adjust_stroke(&mut mask, f32::from(key.stroke_bias) * em / 1000.);
        bearing = bearing.map(|p| p - pad);
    }
    let (dx, dy) = if let Some([horizontal, vertical]) = grid {
        if key.aa != Antialias::Mono {
            let x = horizontal.weights(key.phase[0], bearing[0], mask.width());
            let y = vertical.weights(key.phase[1], bearing[1], mask.height());
            grid::compensate(&mut mask, &x, &y);
        }
        let (dx, columns) = horizontal.samples(key.phase[0], bearing[0], mask.width());
        let (dy, rows) = vertical.samples(key.phase[1], bearing[1], mask.height());
        mask = GrayImage::from_fn(columns.len() as u32, rows.len() as u32, |x, y| {
            *mask.get_pixel(columns[x as usize], rows[y as usize])
        });
        (dx, dy)
    } else {
        let sy = dpr / params.scale_factor;
        let sx = sy * stretch;
        let width = ((mask.width() as f32 * sx).round() as u32).max(1);
        let height = ((mask.height() as f32 * sy).round() as u32).max(1);
        if (width, height) != mask.dimensions() {
            let filter = if key.aa == Antialias::Mono && sx >= 1. && sy >= 1. {
                imageops::FilterType::Nearest
            } else {
                imageops::FilterType::Triangle
            };
            mask = imageops::resize(&mask, width, height, filter);
        }
        (
            (bearing[0] as f32 * sx).round(),
            (bearing[1] as f32 * sy).round(),
        )
    };
    let value = if key.white { 255 } else { 0 };
    let rgba = RgbaImage::from_fn(mask.width(), mask.height(), |x, y| {
        let coverage = mask.get_pixel(x, y).0[0];
        let alpha = match key.aa {
            Antialias::Gray => coverage,
            Antialias::Contrast => ((i32::from(coverage) - 128) * 3 / 2 + 128).clamp(0, 255) as u8,
            Antialias::Mono => {
                if coverage >= 105 {
                    255
                } else {
                    0
                }
            }
        };
        Rgba([value, value, value, alpha])
    });
    Some(Tile {
        dx,
        dy,
        image: Arc::new(RenderImage::new(vec![Frame::new(rgba)])),
    })
}
