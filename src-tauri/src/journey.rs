//! The window follows the mouse except while walking to or from a text-field
//! perch. Keep its centre in physical desktop pixels, including negative ones.
use windows_sys::Win32::Foundation::POINT;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Follow,
    Walk,
    Sit,
    Run,
}

impl Mode {
    pub fn traveling(self) -> bool {
        matches!(self, Self::Walk | Self::Run)
    }
}

#[derive(Default)]
pub struct Journey {
    x: f64,
    y: f64,
    mode: Mode,
    distance: f64,
    stride_speed: f64,
    heading: f64,
}

pub struct Frame {
    pub center: POINT,
    pub mode: Mode,
    pub heading: f64,
    // Blend the cat's local offset from the last pose to its new anchor.
    pub blend: f64,
}

impl Journey {
    pub fn at(p: POINT) -> Self {
        Self {
            x: p.x.into(),
            y: p.y.into(),
            ..Self::default()
        }
    }

    pub fn advance(&mut self, mouse: POINT, corner: Option<POINT>, scale: f64, dt: f64) -> Frame {
        let goal = corner.unwrap_or(mouse);
        let dx = f64::from(goal.x) - self.x;
        let dy = f64::from(goal.y) - self.y;
        let gap = dx.hypot(dy);
        let direction = if corner.is_some() {
            Mode::Walk
        } else {
            Mode::Run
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
                self.stride_speed = if direction == Mode::Walk {
                    420.0_f64.max(gap / scale / 3.4)
                } else {
                    1650.0_f64.max(gap / scale / 1.15)
                };
            }
            if gap > 0.5 {
                self.heading = dx.atan2(dy);
            }
            let remaining = gap / scale;
            let brake = (remaining / 110.).clamp(0.14, 1.).sqrt();
            let amount = self.stride_speed * brake * dt.clamp(0., 0.05);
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
                blend = if direction == Mode::Walk {
                    (self.distance / (self.distance + left).min(140.)).min(1.)
                } else {
                    1. - (left / (self.distance + left).min(180.)).min(1.)
                };
            }
        }
        Frame {
            center: POINT {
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
            let mouse = POINT { x: -1800, y: -200 };
            let corner = POINT { x: -60, y: 1000 };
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
                assert_eq!(f.mode, Mode::Walk);
                walk_frames += 1;
            }
            assert!(walk_frames > 60 && walk_frames < 225);
            let f = path.advance(mouse, Some(corner), scale, 0.02);
            assert_eq!((f.center.x, f.center.y), (corner.x, corner.y));
            let mut run_frames = 0;
            for i in 0..130 {
                let target = POINT {
                    x: mouse.x + i * 2,
                    y: mouse.y,
                };
                let f = path.advance(target, None, scale, 1. / 60.);
                if f.mode == Mode::Follow {
                    assert_eq!((f.center.x, f.center.y), (target.x, target.y));
                    break;
                }
                assert_eq!(f.mode, Mode::Run);
                run_frames += 1;
            }
            assert!(run_frames > 10 && run_frames < 90 && run_frames < walk_frames);
        }
    }

    #[test]
    fn changing_focus_reverses_in_place() {
        let ball = POINT { x: 20, y: 88 };
        let destination = Some(POINT { x: 1800, y: 800 });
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
            (Mode::Walk, Mode::Run, Mode::Walk)
        );
    }
}
