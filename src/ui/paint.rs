mod glyph;
mod rules;
use crate::config::{Antialias, DisplaySettings};

use super::{
    Action,
    geometry::{Projection, Rect, rect},
};
use gpui::{Bounds, ContentMask, PathBuilder, Pixels, Window, fill, point, px, rgb, size};

pub use glyph::GlyphCache;

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy)]
pub enum Face {
    Medium,
    Bold,
    Digits,
    Reverse,
}

pub struct Label {
    aa: Antialias,
    weight: u32,
    area: Rect,
    text: String,
    font_size: f32,
    face: Face,
    align: Align,
}

enum Mark {
    Fill(Rect, bool),
    Rule(Rect, f32, rules::Kind),
    Line(Vec<(f32, f32)>, f32),
    Text(Label),
    Clipped(Box<Sheet>, Rect),
}

pub struct Sheet {
    pub map: Projection,
    aa: Antialias,
    weight: u32,
    stroke: f32,
    pub controls: Vec<(Rect, Action)>,
    marks: Vec<Mark>,
}

impl Sheet {
    pub fn new(map: Projection, display: &DisplaySettings) -> Self {
        Self {
            map,
            aa: display.antialias,
            weight: display.font_weight,
            stroke: display.stroke_px as f32,
            controls: Vec::new(),
            marks: Vec::new(),
        }
    }

    pub fn hit(&mut self, area: Rect, action: Action) {
        self.controls.push((area, action));
    }

    pub fn ink(&mut self, area: Rect) {
        if area.w > 0. && area.h > 0. {
            self.marks.push(Mark::Fill(area, false));
        }
    }

    pub fn white(&mut self, area: Rect) {
        self.marks.push(Mark::Fill(area, true));
    }

    pub fn clip_sheet(&mut self, previous: Sheet, area: Rect) {
        self.marks.push(Mark::Clipped(Box::new(previous), area));
    }

    pub fn frame(&mut self, area: Rect, thickness: f32) {
        self.frame_px(area, thickness * self.stroke / 2.);
    }

    pub fn frame_px(&mut self, area: Rect, pixels: f32) {
        self.marks
            .push(Mark::Rule(area, pixels, rules::Kind::Frame));
    }

    pub fn rule(&mut self, area: Rect) {
        let (kind, width) = if area.w > area.h {
            (rules::Kind::Horizontal, area.h)
        } else {
            (rules::Kind::Vertical, area.w)
        };
        self.marks
            .push(Mark::Rule(area, width * self.stroke / 2., kind));
    }

    pub fn line(&mut self, points: impl Into<Vec<(f32, f32)>>, thickness: f32) {
        self.marks
            .push(Mark::Line(points.into(), thickness * self.stroke / 2.));
    }

    pub fn label(
        &mut self,
        area: Rect,
        text: impl Into<String>,
        font_size: f32,
        face: Face,
        align: Align,
    ) {
        self.styled_label(area, text, font_size, face, align, (self.aa, self.weight))
    }

    pub fn styled_label(
        &mut self,
        area: Rect,
        text: impl Into<String>,
        font_size: f32,
        face: Face,
        align: Align,
        (aa, weight): (Antialias, u32),
    ) {
        let text = text.into();
        if !text.is_empty() && area.w > 0. && area.h > 0. {
            self.marks.push(Mark::Text(Label {
                aa,
                weight,
                area,
                text,
                font_size,
                face,
                align,
            }));
        }
    }

    pub fn button(&mut self, area: Rect, text: impl Into<String>, selected: bool, action: Action) {
        if selected {
            self.ink(area);
        } else {
            self.frame(area, 2.);
        }
        self.label(
            area.inset(9., 0.),
            text,
            23.,
            if selected {
                Face::Reverse
            } else {
                Face::Medium
            },
            Align::Center,
        );
        self.hit(area, action);
    }

    pub fn focus_ring(&mut self, index: usize) {
        if let Some((r, _)) = self.controls.get(index) {
            let r = r.inset(-5., -5.);
            self.frame(r, 2.);
            self.ink(rect(r.cx() - 14., r.bottom() - 3., 28., 5.));
        }
    }

    pub fn draw(self, window: &mut Window, cache: &mut GlyphCache) {
        let dpr = window.scale_factor();
        let map = self.map;
        let mask = ContentMask {
            bounds: map.bounds(map.paper),
        };
        cache.begin_frame(map, dpr);
        window.with_content_mask(Some(mask), |window| {
            for mark in self.marks {
                match mark {
                    Mark::Clipped(sheet, r) => {
                        let mask = ContentMask {
                            bounds: map.bounds(r),
                        };
                        window.with_content_mask(Some(mask), |window| sheet.draw(window, cache));
                    }
                    Mark::Fill(r, white) => {
                        let color = if white { 0xffffff } else { 0 };
                        window.paint_quad(fill(map.pixels(r, dpr), rgb(color)));
                    }
                    Mark::Rule(area, width, kind) => {
                        rules::draw(window, map, dpr, area, width, kind, self.aa)
                    }
                    Mark::Line(points, thickness) => {
                        if self.aa == Antialias::Mono {
                            for pair in points.windows(2) {
                                binary_line(window, map, pair[0], pair[1], thickness, dpr);
                            }
                        } else if let Some(&(x, y)) = points.first() {
                            let width = (thickness * map.sx.min(map.sy) * dpr).round().max(1.);
                            let mut path = PathBuilder::stroke(px(width / dpr));
                            path.move_to(point(px(map.x(x)), px(map.y(y))));
                            for (x, y) in points.into_iter().skip(1) {
                                path.line_to(point(px(map.x(x)), px(map.y(y))));
                            }
                            if let Ok(path) = path.build() {
                                window.paint_path(path, rgb(0));
                            }
                        }
                    }
                    Mark::Text(label) => cache.draw_label(label, map, window),
                }
            }
        });
    }
}

// Group runs of identical scanlines. Integer device-pixel quads have no antialiased fringe.
fn binary_line(
    window: &mut Window,
    map: Projection,
    a: (f32, f32),
    b: (f32, f32),
    thickness: f32,
    dpr: f32,
) {
    // In corrected mode rasterize the stroke in panel pixels, then project the
    // runs. Drawing at signal resolution instead would give diagonals a heavier
    // stroke and a different slope after the controller downsamples them.
    let xy = |(x, y)| {
        let (x, y) = match map.panel_grid {
            Some(scale) => (x * scale, y * scale),
            None => (map.x(x) * dpr, map.y(y) * dpr),
        };
        (x.round() as i32, y.round() as i32)
    };
    let (a, b) = (xy(a), xy(b));
    let scale = map.panel_grid.unwrap_or(map.sx.min(map.sy) * dpr);
    let width = (thickness * scale).round().max(1.) as i32;
    let steep = (b.1 - a.1).abs() > (b.0 - a.0).abs();
    let flip = |(x, y)| if steep { (y, x) } else { (x, y) };
    let (mut a, mut b) = (flip(a), flip(b));
    if a.0 > b.0 {
        std::mem::swap(&mut a, &mut b);
    }
    let dx = (b.0 - a.0).max(1) as f32;
    let slope = (b.1 - a.1) as f32 / dx;
    let mut start = a.0;
    let mut previous = a.1;
    for end in a.0 + 1..=b.0 + 1 {
        let y = a.1 + ((end - a.0) as f32 * slope).round() as i32;
        if y != previous || end > b.0 {
            let (x, y0) = flip((start - width / 2, previous - width / 2));
            let (w, h) = flip((end - start + width - 1, width));
            let bounds = if let Some(grid) = map.panel_grid {
                let r = rect(
                    x as f32 / grid,
                    y0 as f32 / grid,
                    w as f32 / grid,
                    h as f32 / grid,
                );
                map.pixels(r, dpr)
            } else {
                let dp = |n: i32| -> Pixels { px(n as f32 / dpr) };
                Bounds::new(point(dp(x), dp(y0)), size(dp(w), dp(h)))
            };
            window.paint_quad(fill(bounds, rgb(0)));
            previous = y;
            start = end;
        }
    }
}
