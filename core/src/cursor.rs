//! Touch cursor position on the phone screen.

use crate::tinydroid::{SCREEN_HEIGHT, SCREEN_WIDTH};

/// Movement step for one D-pad press, in screen pixels.
pub const STEP: i16 = 24;
/// Distance from the screen edge kept free so the cursor ring stays visible.
const MARGIN: i32 = 14;
const MAX_X: i32 = SCREEN_WIDTH as i32 - 1 - MARGIN;
const MAX_Y: i32 = SCREEN_HEIGHT as i32 - 1 - MARGIN;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    x: i32,
    y: i32,
}

impl Cursor {
    pub fn new() -> Self {
        Self {
            x: (SCREEN_WIDTH / 2) as i32,
            y: (SCREEN_HEIGHT / 2) as i32,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn move_by(&mut self, dx: i16, dy: i16) {
        self.x = (self.x + i32::from(dx)).clamp(MARGIN, MAX_X);
        self.y = (self.y + i32::from(dy)).clamp(MARGIN, MAX_Y);
    }

    pub fn position(&self) -> (u16, u16) {
        (self.x as u16, self.y as u16)
    }
}

impl Default for Cursor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_to_the_screen_with_margin() {
        let mut cursor = Cursor::new();
        assert_eq!(cursor.position(), (256, 512));
        cursor.move_by(-1000, 0);
        assert_eq!(cursor.position(), (MARGIN as u16, 512));
        cursor.move_by(2000, 2000);
        assert_eq!(cursor.position(), (MAX_X as u16, MAX_Y as u16));
    }
}
