//! X11, macOS and shell bridges use bit 0 for left, 1 for right and 2 for middle.
#[derive(Default)]
pub struct Buttons {
    last: u8,
    start: Option<(i32, i32)>,
    dragging: bool,
}
impl Buttons {
    pub fn update(
        &mut self,
        x: i32,
        y: i32,
        down: u8,
        press: u8,
        wheel: i32,
        scale: f64,
    ) -> Option<(u8, bool, i32)> {
        let edge = (down & !self.last) | press;
        self.last = down;
        let swat = if edge & 4 != 0 { 3 } else { edge & 3 };
        if edge & 1 != 0 {
            self.start = Some((x, y))
        }
        if down & 1 == 0 {
            self.start = None
        }
        let dragging = self.start.is_some_and(|(sx, sy)| {
            self.dragging || f64::from(x.abs_diff(sx).max(y.abs_diff(sy))) >= 5. * scale
        });
        let changed = dragging != self.dragging;
        self.dragging = dragging;
        (changed || swat != 0 || wheel != 0).then_some((swat, dragging, wheel.clamp(-2400, 2400)))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paired_clicks_drag_dpi_and_scroll() {
        let mut b = Buttons::default();
        assert_eq!(b.update(-62, 12, 1, 1, 0, 2.), Some((1, false, 0)));
        assert_eq!(b.update(-53, 12, 1, 0, 0, 2.), None);
        assert_eq!(b.update(-52, 12, 1, 0, 0, 2.), Some((0, true, 0)));
        assert_eq!(b.update(-52, 12, 0, 0, 0, 2.), Some((0, false, 0)));
        assert_eq!(b.update(12, 12, 0, 4, -120, 1.), Some((3, false, -120)));
        assert_eq!(b.update(12, 12, 0, 2, 120, 1.), Some((2, false, 120)));
    }
}
