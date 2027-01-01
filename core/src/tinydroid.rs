//! Tinydroid `--serve` wire protocol: screen updates, audio and input commands.

use std::fmt;

pub const SCREEN_WIDTH: u32 = 512;
pub const SCREEN_HEIGHT: u32 = 1024;
/// Density that gives the 512 px screen a standard 360 dp wide phone layout.
pub const SCREEN_DPI: u32 = 228;
pub const AUDIO_RATE: u32 = 48_000;
pub const AUDIO_CHANNELS: u16 = 2;

pub const KEYCODE_HOME: u32 = 3;
pub const KEYCODE_BACK: u32 = 4;
pub const KEYCODE_DPAD_LEFT: u32 = 21;
pub const KEYCODE_DPAD_RIGHT: u32 = 22;
pub const KEYCODE_ENTER: u32 = 66;
pub const KEYCODE_DEL: u32 = 67;
pub const KEYCODE_MEDIA_PLAY: u32 = 126;
pub const KEYCODE_MEDIA_PAUSE: u32 = 127;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    Down,
    Move,
    Up,
    Cancel,
}

impl TouchPhase {
    pub fn wire(self) -> u8 {
        match self {
            Self::Down => 0,
            Self::Move => 2,
            Self::Up => 1,
            Self::Cancel => 3,
        }
    }
}

pub fn touch(phase: TouchPhase, x: u32, y: u32) -> String {
    format!("t {} {x} {y}", phase.wire())
}

pub fn key(down: bool, keycode: u32) -> String {
    format!("k {} {keycode} 0", u8::from(!down))
}

pub fn text(s: &str) -> String {
    format!("x {s}")
}

/// Audio messages start with a zero u16 where screen updates carry their width.
pub fn is_audio(payload: &[u8]) -> bool {
    payload.len() >= 2 && payload[0] == 0 && payload[1] == 0
}

/// Converts a Tinydroid audio message (4 zero bytes, then s16le stereo) into f32 samples.
pub fn s16le_to_f32(payload: &[u8], out: &mut Vec<f32>) {
    out.clear();
    if payload.len() <= 4 {
        return;
    }
    let bytes = &payload[4..4 + (payload.len() - 4) / 2 * 2];
    out.reserve(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        out.push(f32::from(i16::from_le_bytes(*pair)) / 32768.0);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameError {
    ShortHeader,
    WrongSize,
    OutOfBounds,
    Truncated,
    BadRun,
    TrailingData,
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::ShortHeader => "screen update has no header",
            Self::WrongSize => "screen update has an unexpected screen size",
            Self::OutOfBounds => "screen update rectangle is outside the screen",
            Self::Truncated => "screen update ends before the pixel data",
            Self::BadRun => "screen update has an invalid run",
            Self::TrailingData => "screen update has trailing bytes",
        };
        f.write_str(text)
    }
}

impl std::error::Error for FrameError {}

/// RGBA framebuffer updated in place from Tinydroid's run-length screen messages.
pub struct Framebuffer {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Framebuffer {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            rgba: vec![0; (width * height * 4) as usize],
        }
    }

    pub fn clear(&mut self) {
        self.rgba.fill(0);
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// Applies one reassembled screen message. The header names the screen size and
    /// the dirty rectangle; rows follow as runs of one colour or literal colours.
    pub fn apply_screen_update(&mut self, payload: &[u8]) -> Result<(), FrameError> {
        if payload.len() < 12 {
            return Err(FrameError::ShortHeader);
        }
        let header = |index: usize| {
            u32::from(u16::from_le_bytes([
                payload[index * 2],
                payload[index * 2 + 1],
            ]))
        };
        if header(0) != self.width || header(1) != self.height {
            return Err(FrameError::WrongSize);
        }
        let x = header(2) as usize;
        let y = header(3) as usize;
        let w = header(4) as usize;
        let h = header(5) as usize;
        if x + w > self.width as usize || y + h > self.height as usize {
            return Err(FrameError::OutOfBounds);
        }
        let mut at = 12;
        let stride = self.width as usize * 4;
        if w > 0 && h > 0 {
            for row in y..y + h {
                let row_at = row * stride;
                let mut col = x;
                let end = x + w;
                while col < end {
                    let tag = read_u32(payload, &mut at)?;
                    if tag & 0x8000_0000 != 0 {
                        let count = (tag & 0xffff) as usize;
                        if count == 0 || col + count > end {
                            return Err(FrameError::BadRun);
                        }
                        for _ in 0..count {
                            let colour = read_u32(payload, &mut at)?;
                            let start = row_at + col * 4;
                            self.rgba[start..start + 4].copy_from_slice(&colour.to_le_bytes());
                            col += 1;
                        }
                    } else {
                        let count = tag as usize;
                        if count == 0 || col + count > end {
                            return Err(FrameError::BadRun);
                        }
                        let colour = read_u32(payload, &mut at)?;
                        let start = row_at + col * 4;
                        let bytes = colour.to_le_bytes();
                        for pixel in self.rgba[start..start + count * 4].as_chunks_mut::<4>().0 {
                            *pixel = bytes;
                        }
                        col += count;
                    }
                }
            }
        }
        if at != payload.len() {
            return Err(FrameError::TrailingData);
        }
        Ok(())
    }
}

fn read_u32(payload: &[u8], at: &mut usize) -> Result<u32, FrameError> {
    if *at + 4 > payload.len() {
        return Err(FrameError::Truncated);
    }
    let value = u32::from_le_bytes(payload[*at..*at + 4].try_into().unwrap());
    *at += 4;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_u16(out: &mut Vec<u8>, value: u16) {
        out.extend_from_slice(&value.to_le_bytes());
    }

    fn push_u32(out: &mut Vec<u8>, value: u32) {
        out.extend_from_slice(&value.to_le_bytes());
    }

    fn colour(r: u8, g: u8, b: u8) -> u32 {
        u32::from_le_bytes([r, g, b, 255])
    }

    #[test]
    fn applies_repeat_and_literal_runs() {
        let mut fb = Framebuffer::new(SCREEN_WIDTH, SCREEN_HEIGHT);
        let mut frame = Vec::new();
        for value in [512u16, 1024, 10, 20, 5, 2] {
            push_u16(&mut frame, value);
        }
        // row 20: 3x red, then literal blue and green
        push_u32(&mut frame, 3);
        push_u32(&mut frame, colour(255, 0, 0));
        push_u32(&mut frame, 0x8000_0002);
        push_u32(&mut frame, colour(0, 0, 255));
        push_u32(&mut frame, colour(0, 255, 0));
        // row 21: 2x cyan, 3x white
        push_u32(&mut frame, 2);
        push_u32(&mut frame, colour(0, 255, 255));
        push_u32(&mut frame, 3);
        push_u32(&mut frame, colour(255, 255, 255));

        fb.apply_screen_update(&frame).unwrap();
        let pixel = |row: usize, col: usize| -> [u8; 4] {
            let at = (row * SCREEN_WIDTH as usize + col) * 4;
            fb.rgba()[at..at + 4].try_into().unwrap()
        };
        assert_eq!(pixel(20, 10), [255, 0, 0, 255]);
        assert_eq!(pixel(20, 12), [255, 0, 0, 255]);
        assert_eq!(pixel(20, 13), [0, 0, 255, 255]);
        assert_eq!(pixel(20, 14), [0, 255, 0, 255]);
        assert_eq!(pixel(21, 11), [0, 255, 255, 255]);
        assert_eq!(pixel(21, 12), [255, 255, 255, 255]);
        assert_eq!(pixel(21, 14), [255, 255, 255, 255]);
        assert_eq!(pixel(0, 0), [0, 0, 0, 0]);
    }

    #[test]
    fn rejects_invalid_updates() {
        let mut fb = Framebuffer::new(512, 1024);
        assert_eq!(
            fb.apply_screen_update(&[0; 8]),
            Err(FrameError::ShortHeader)
        );

        let mut wrong = Vec::new();
        for value in [720u16, 1280, 0, 0, 1, 1] {
            push_u16(&mut wrong, value);
        }
        push_u32(&mut wrong, 1);
        push_u32(&mut wrong, colour(1, 2, 3));
        assert_eq!(fb.apply_screen_update(&wrong), Err(FrameError::WrongSize));

        let mut short = Vec::new();
        for value in [512u16, 1024, 0, 0, 2, 1] {
            push_u16(&mut short, value);
        }
        push_u32(&mut short, 2);
        assert_eq!(fb.apply_screen_update(&short), Err(FrameError::Truncated));

        let mut trailing = Vec::new();
        for value in [512u16, 1024, 0, 0, 1, 1] {
            push_u16(&mut trailing, value);
        }
        push_u32(&mut trailing, 1);
        push_u32(&mut trailing, colour(1, 2, 3));
        push_u32(&mut trailing, 0);
        assert_eq!(
            fb.apply_screen_update(&trailing),
            Err(FrameError::TrailingData)
        );
    }

    #[test]
    fn command_formats_match_tinydroid() {
        assert_eq!(touch(TouchPhase::Down, 256, 512), "t 0 256 512");
        assert_eq!(touch(TouchPhase::Move, 1, 2), "t 2 1 2");
        assert_eq!(touch(TouchPhase::Up, 3, 4), "t 1 3 4");
        assert_eq!(touch(TouchPhase::Cancel, 5, 6), "t 3 5 6");
        assert_eq!(key(true, KEYCODE_ENTER), "k 0 66 0");
        assert_eq!(key(false, KEYCODE_BACK), "k 1 4 0");
        assert_eq!(text("hello world"), "x hello world");
    }

    #[test]
    fn converts_audio_messages() {
        assert!(is_audio(&[0, 0, 0, 0, 1, 2]));
        assert!(!is_audio(&[0, 2, 0, 4]));
        let mut payload = vec![0u8; 4];
        payload.extend_from_slice(&0x4000i16.to_le_bytes());
        payload.extend_from_slice(&(-0x4000i16).to_le_bytes());
        let mut out = Vec::new();
        s16le_to_f32(&payload, &mut out);
        assert_eq!(out, vec![0.5, -0.5]);
    }
}
