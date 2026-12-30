use super::{
    geometry::{Rect, rect},
    paint::Sheet,
};
use crate::config::Kind;
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
pub enum Icon {
    Brand,
    Monitor(Kind),
    Settings,
    Clear,
    Clock,
    Expand,
    Down,
    Up,
    Chevron,
}

impl Sheet {
    pub fn icon(&mut self, area: Rect, icon: Icon) {
        let s = area.w.min(area.h) / 24.;
        let (left, top) = (area.cx() - 12. * s, area.cy() - 12. * s);
        let r = |x: f32, y: f32, w: f32, h: f32| rect(left + x * s, top + y * s, w * s, h * s);
        let p = |x: f32, y: f32| (left + x * s, top + y * s);
        let stroke = 2. * s;
        match icon {
            Icon::Brand => {
                self.ink(area);
                for (i, h) in [6., 13., 9., 16.].into_iter().enumerate() {
                    self.white(r(4. + i as f32 * 4.5, 20. - h, 2.7, h));
                }
            }
            Icon::Monitor(Kind::Cpu) => {
                self.frame(r(4., 4., 16., 16.), stroke);
                self.ink(r(8., 8., 8., 8.));
                for x in [6., 11., 16.] {
                    self.ink(r(x, 1., 2., 4.));
                    self.ink(r(x, 19., 2., 4.));
                    self.ink(r(1., x, 4., 2.));
                    self.ink(r(19., x, 4., 2.));
                }
            }
            Icon::Monitor(Kind::Gpu) => {
                self.frame(r(2., 4., 20., 15.), stroke);
                self.ink(r(0., 1., 2., 19.));
                self.ink(r(5., 19., 10., 3.));
                self.ink(r(6., 9., 5., 5.));
                self.ink(r(14., 9., 5., 5.));
            }
            Icon::Monitor(Kind::Memory) => {
                self.frame(r(1., 5., 22., 13.), stroke);
                for x in [5., 10.5, 16.] {
                    self.ink(r(x, 9., 3., 5.));
                }
                for x in [4., 8., 14., 18.] {
                    self.ink(r(x, 17., 2., 3.));
                }
            }
            Icon::Monitor(Kind::Disk) => {
                self.frame(r(1., 11., 22., 10.), stroke);
                self.line([p(2., 12.), p(5., 4.), p(19., 4.), p(22., 12.)], stroke);
                self.ink(r(5., 15., 6., 2.));
                self.ink(r(17., 15., 2., 2.));
            }
            Icon::Monitor(Kind::Network) => {
                self.line([p(2., 15.), p(6.5, 20.), p(11., 15.)], stroke);
                self.ink(r(5.5, 3., 2., 17.));
                self.line([p(13., 9.), p(17.5, 4.), p(22., 9.)], stroke);
                self.ink(r(16.5, 4., 2., 17.));
            }
            Icon::Clear => {
                self.frame(r(2., 3., 20., 18.), stroke);
                self.ink(r(2., 3., 10., 18.));
            }
            Icon::Settings => {
                for (x, y) in [(8., 5.), (16., 12.), (10., 19.)] {
                    self.ink(r(1., y - 1., 22., 2.));
                    self.ink(r(x - 2., y - 3., 4., 6.));
                }
            }
            Icon::Expand => {
                for (x, y) in [(2., 2.), (16., 2.), (2., 16.), (16., 16.)] {
                    self.ink(r(x, if y < 10. { 2. } else { 20. }, 6., 2.));
                    self.ink(r(if x < 10. { 2. } else { 20. }, y, 2., 6.));
                }
            }
            Icon::Clock => {
                self.ellipse(r(2., 2., 20., 20.), stroke);
                self.line([p(12., 6.), p(12., 12.), p(16., 14.)], stroke);
            }
            Icon::Down | Icon::Up => {
                self.ink(r(10.75, 2., 2.5, 20.));
                let (tip, arm) = if matches!(icon, Icon::Down) {
                    (21., 14.)
                } else {
                    (3., 10.)
                };
                self.line([p(5., arm), p(12., tip), p(19., arm)], 2.5 * s);
            }
            Icon::Chevron => self.line([p(5., 9.), p(12., 16.), p(19., 9.)], 2.5 * s),
        }
    }

    pub fn ellipse(&mut self, area: Rect, thickness: f32) {
        let count = (area.w.max(area.h) as usize).clamp(36, 360);
        let points = (0..=count)
            .map(|i| {
                let angle = TAU * i as f32 / count as f32;
                (
                    area.cx() + area.w * 0.5 * angle.cos(),
                    area.cy() + area.h * 0.5 * angle.sin(),
                )
            })
            .collect::<Vec<_>>();
        self.line(points, thickness);
    }
}
