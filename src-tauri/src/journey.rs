//! The window follows the mouse except while walking to or from a text-field
//! perch. Keep its centre in physical desktop pixels, including negative ones.
use crate::settings::{Gait, Studio};
#[cfg(windows)]
use windows_sys::Win32::Foundation::POINT as Point;
#[cfg(unix)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Follow,
    Outbound,
    Sit,
    Returning,
}

impl Mode {
    pub fn traveling(self) -> bool {
        matches!(self, Self::Outbound | Self::Returning)
    }
}

#[derive(Default)]
pub struct Journey {
    x: f64,
    y: f64,
    mode: Mode,
    distance: f64,
    start_distance: f64,
    pub preferences: Studio,
    heading: f64,
}

pub struct Frame {
    pub center: Point,
    pub mode: Mode,
    pub heading: f64,
    // Blend the cat's local offset from the last pose to its new anchor.
    pub blend: f64,
}

impl Journey {
    pub fn at(p: Point) -> Self {
        Self {
            x: p.x.into(),
            y: p.y.into(),
            ..Self::default()
        }
    }

    pub fn advance(&mut self, mouse: Point, corner: Option<Point>, scale: f64, dt: f64) -> Frame {
        let goal = corner.unwrap_or(mouse);
        let dx = f64::from(goal.x) - self.x;
        let dy = f64::from(goal.y) - self.y;
        let gap = dx.hypot(dy);
        let direction = if corner.is_some() {
            Mode::Outbound
        } else {
            Mode::Returning
        };
        let mut blend = 1.;
        if corner.is_none() && self.mode == Mode::Follow {
            self.x = goal.x.into();
            self.y = goal.y.into();
        } else {
            if self.mode != direction {
                self.distance = 0.;
                // Bound travel time on large desktops. Don't restart the
                // acceleration ramp whenever the ball changes position.
                self.start_distance = gap / scale;
            }
            if gap > 0.5 {
                self.heading = dx.atan2(dy);
            }
            let remaining = gap / scale;
            let brake = (remaining / 110.).clamp(0.14, 1.).sqrt();
            let (gait, factor) = if direction == Mode::Outbound {
                (self.preferences.out, self.preferences.away_speed)
            } else {
                (self.preferences.back, self.preferences.return_speed)
            };
            let speed = if gait == Gait::Walk {
                420.0_f64.max(self.start_distance / 3.4)
            } else {
                1650.0_f64.max(self.start_distance / 1.15)
            };
            let amount = speed * f64::from(factor) / 100. * brake * dt.clamp(0., 0.05);
            if remaining <= amount || gap < 0.5 {
                self.x = goal.x.into();
                self.y = goal.y.into();
                self.mode = if corner.is_some() {
                    Mode::Sit
                } else {
                    Mode::Follow
                };
            } else {
                self.mode = direction;
                self.distance += amount;
                self.x += dx * amount / remaining;
                self.y += dy * amount / remaining;
                let left = remaining - amount;
                // Near either endpoint, shift from the ball-relative anchor
                // to the feet (or back) without a jump on the handoff frame.
                blend = if direction == Mode::Outbound {
                    (self.distance / (self.distance + left).min(140.)).min(1.)
                } else {
                    1. - (left / (self.distance + left).min(180.)).min(1.)
                };
            }
        }
        Frame {
            center: Point {
                x: self.x.round() as i32,
                y: self.y.round() as i32,
            },
            mode: self.mode,
            heading: self.heading,
            blend,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_then_chases_a_moving_target_at_every_scale() {
        for scale in [0.75, 1., 1.5, 2.8] {
            let mouse = Point { x: -1800, y: -200 };
            let corner = Point { x: -60, y: 1000 };
            let mut path = Journey::at(mouse);
            let mut last = mouse;
            let mut walk_frames = 0;
            for _ in 0..240 {
                let f = path.advance(mouse, Some(corner), scale, 1. / 60.);
                assert!(f.center.x >= last.x && f.center.y >= last.y);
                assert!((0.0..=1.).contains(&f.blend));
                last = f.center;
                if f.mode == Mode::Sit {
                    break;
                }
                assert_eq!(f.mode, Mode::Outbound);
                walk_frames += 1;
            }
            assert!(walk_frames > 60 && walk_frames < 225);
            let f = path.advance(mouse, Some(corner), scale, 0.02);
            assert_eq!((f.center.x, f.center.y), (corner.x, corner.y));
            let mut run_frames = 0;
            for i in 0..130 {
                let target = Point {
                    x: mouse.x + i * 2,
                    y: mouse.y,
                };
                let f = path.advance(target, None, scale, 1. / 60.);
                if f.mode == Mode::Follow {
                    assert_eq!((f.center.x, f.center.y), (target.x, target.y));
                    break;
                }
                assert_eq!(f.mode, Mode::Returning);
                run_frames += 1;
            }
            assert!(run_frames > 10 && run_frames < 90 && run_frames < walk_frames);
        }
    }

    #[test]
    fn direction_and_gait_are_independent() {
        let p = Point { x: 0, y: 0 };
        let corner = Some(Point { x: 960, y: 0 });
        let mut a = Journey::at(p);
        let mut b = Journey::at(p);
        b.preferences.out = Gait::Run;
        b.preferences.back = Gait::Walk;
        assert!(a.advance(p, corner, 1., 0.02).center.x < b.advance(p, corner, 1., 0.02).center.x);
        for route in [&mut a, &mut b] {
            for _ in 0..100 {
                route.advance(p, corner, 1., 0.04);
            }
        }
        assert!(a.advance(p, None, 1., 0.02).center.x < b.advance(p, None, 1., 0.02).center.x);
    }

    #[test]
    fn changing_focus_reverses_in_place() {
        let ball = Point { x: 20, y: 88 };
        let destination = Some(Point { x: 1800, y: 800 });
        let mut path = Journey::at(ball);
        for _ in 0..20 {
            path.advance(ball, destination, 1., 0.02);
        }
        let a = path.advance(ball, destination, 1., 0.02);
        let b = path.advance(ball, None, 1., 0.02);
        let c = path.advance(ball, destination, 1., 0.02);
        assert!(b.center.x < a.center.x && b.center.x > ball.x);
        assert!(c.center.x > b.center.x && c.center.x < a.center.x);
        assert_eq!(
            (a.mode, b.mode, c.mode),
            (Mode::Outbound, Mode::Returning, Mode::Outbound)
        );
    }
}
