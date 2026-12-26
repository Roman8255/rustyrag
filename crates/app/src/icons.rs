//! Small line icons drawn with the painter (no image files needed).
use egui::{pos2, Color32, Painter, Pos2, Rect, Shape, Stroke};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Search,
    File,
    Cpu,
    Gear,
    Folder,
    Check,
    Close,
    Upload,
    Sparkle,
    Lock,
    Alert,
    Chart,
}

fn line(p: &Painter, a: Pos2, b: Pos2, s: Stroke) {
    p.line_segment([a, b], s);
}

fn poly(p: &Painter, pts: Vec<Pos2>, s: Stroke) {
    p.add(Shape::line(pts, s));
}

fn arc(c: Pos2, r: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    (0..=24)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / 24.0;
            pos2(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect()
}

pub fn draw(p: &Painter, icon: Icon, rect: Rect, color: Color32) {
    use std::f32::consts::{PI, TAU};
    let c = rect.center();
    let u = rect.width().min(rect.height()) / 20.0; // design grid is 20x20
    let s = Stroke::new(1.6 * u.max(0.8), color);
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    match icon {
        Icon::Chart => {
            line(p, q(-8.0, 8.0), q(8.0, 8.0), s);
            line(p, q(-5.0, 8.0), q(-5.0, 1.0), s);
            line(p, q(0.0, 8.0), q(0.0, -8.0), s);
            line(p, q(5.0, 8.0), q(5.0, -3.0), s);
        }
        Icon::Search => {
            p.circle_stroke(q(-1.5, -1.5), 6.0 * u, s);
            line(p, q(3.0, 3.0), q(8.0, 8.0), s);
        }
        Icon::File => {
            poly(
                p,
                vec![
                    q(-6.0, -8.0),
                    q(2.0, -8.0),
                    q(6.0, -4.0),
                    q(6.0, 8.0),
                    q(-6.0, 8.0),
                    q(-6.0, -8.0),
                ],
                s,
            );
            poly(p, vec![q(2.0, -8.0), q(2.0, -4.0), q(6.0, -4.0)], s);
            line(p, q(-3.0, 0.0), q(3.0, 0.0), s);
            line(p, q(-3.0, 4.0), q(3.0, 4.0), s);
        }
        Icon::Cpu => {
            poly(
                p,
                vec![
                    q(-5.5, -5.5),
                    q(5.5, -5.5),
                    q(5.5, 5.5),
                    q(-5.5, 5.5),
                    q(-5.5, -5.5),
                ],
                s,
            );
            for x in [-2.5, 2.5] {
                line(p, q(x, -8.5), q(x, -5.5), s);
                line(p, q(x, 5.5), q(x, 8.5), s);
                line(p, q(-8.5, x), q(-5.5, x), s);
                line(p, q(5.5, x), q(8.5, x), s);
            }
        }
        Icon::Gear => {
            p.circle_stroke(c, 5.5 * u, s);
            p.circle_stroke(c, 2.0 * u, s);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                line(
                    p,
                    q(5.5 * a.cos(), 5.5 * a.sin()),
                    q(8.5 * a.cos(), 8.5 * a.sin()),
                    s,
                );
            }
        }
        Icon::Folder => {
            poly(
                p,
                vec![
                    q(-8.0, -6.0),
                    q(-3.0, -6.0),
                    q(-1.0, -3.5),
                    q(8.0, -3.5),
                    q(8.0, 6.5),
                    q(-8.0, 6.5),
                    q(-8.0, -6.0),
                ],
                s,
            );
        }
        Icon::Check => poly(
            p,
            vec![q(-6.0, 0.5), q(-2.0, 5.0), q(6.5, -5.0)],
            Stroke::new(2.2 * u.max(0.8), color),
        ),
        Icon::Close => {
            line(p, q(-5.0, -5.0), q(5.0, 5.0), s);
            line(p, q(5.0, -5.0), q(-5.0, 5.0), s);
        }
        Icon::Upload => {
            line(p, q(0.0, 3.0), q(0.0, -8.0), s);
            poly(p, vec![q(-4.5, -3.5), q(0.0, -8.0), q(4.5, -3.5)], s);
            poly(
                p,
                vec![q(-8.0, 2.0), q(-8.0, 7.5), q(8.0, 7.5), q(8.0, 2.0)],
                s,
            );
        }
        Icon::Sparkle => {
            for (x, y, r) in [(-1.5, 1.0, 7.5), (5.5, -5.5, 3.0)] {
                poly(
                    p,
                    vec![
                        q(x, y - r),
                        q(x + r * 0.28, y - r * 0.28),
                        q(x + r, y),
                        q(x + r * 0.28, y + r * 0.28),
                        q(x, y + r),
                        q(x - r * 0.28, y + r * 0.28),
                        q(x - r, y),
                        q(x - r * 0.28, y - r * 0.28),
                        q(x, y - r),
                    ],
                    s,
                );
            }
        }
        Icon::Lock => {
            poly(
                p,
                vec![
                    q(-6.0, -1.0),
                    q(6.0, -1.0),
                    q(6.0, 8.0),
                    q(-6.0, 8.0),
                    q(-6.0, -1.0),
                ],
                s,
            );
            line(p, q(-3.5, -1.0), q(-3.5, -4.0), s);
            line(p, q(3.5, -1.0), q(3.5, -4.0), s);
            poly(p, arc(q(0.0, -4.0), 3.5 * u, PI, TAU), s);
        }
        Icon::Alert => {
            poly(
                p,
                vec![q(0.0, -8.0), q(8.5, 7.0), q(-8.5, 7.0), q(0.0, -8.0)],
                s,
            );
            line(p, q(0.0, -2.5), q(0.0, 2.0), s);
            p.circle_filled(q(0.0, 4.6), 1.1 * u, color);
        }
    }
}
