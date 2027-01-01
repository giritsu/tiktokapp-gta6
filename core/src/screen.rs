//! Phone screen drawing: status pages, text wrapping and the text-mode banner.

use crate::font;
use crate::icon;

pub const WIDTH: usize = 512;
pub const HEIGHT: usize = 1024;
pub const BUFFER_LEN: usize = WIDTH * HEIGHT * 4;

const BACKGROUND: [u8; 4] = [14, 16, 22, 255];
const TEXT: [u8; 4] = [242, 244, 248, 255];
const MUTED: [u8; 4] = [160, 168, 184, 255];
const ACCENT: [u8; 4] = [254, 44, 85, 255];

const DETAIL_SCALE: usize = 2;
const DETAIL_CHARS: usize = 40;
const DETAIL_STEP: usize = 26;

/// Paints only the tile logo centered on the dark phone background for startup.
pub fn paint_logo(rgba: &mut [u8], tile_icon: &[u8]) {
    fill_rect(rgba, WIDTH, 0, 0, WIDTH, HEIGHT, BACKGROUND);
    let side = icon::SIZE as usize;
    blit(
        rgba,
        WIDTH,
        tile_icon,
        side,
        (WIDTH - side) / 2,
        (HEIGHT - side) / 2,
    );
}

/// Paints a status page: icon, headline, then wrapped detail lines. Dark background
/// matches the game phone's dark surface so the page does not flash white in game.
pub fn paint_status(rgba: &mut [u8], tile_icon: &[u8], title: &str, detail: &[String]) {
    fill_rect(rgba, WIDTH, 0, 0, WIDTH, HEIGHT, BACKGROUND);
    blit(
        rgba,
        WIDTH,
        tile_icon,
        icon::SIZE as usize,
        (WIDTH - icon::SIZE as usize) / 2,
        270,
    );
    let title_scale = if title.chars().count() <= 18 { 3 } else { 2 };
    draw_text_centered(rgba, WIDTH, title, 430, title_scale, TEXT);
    let mut y = 500usize;
    for line in detail {
        for wrapped in wrap(line, DETAIL_CHARS) {
            draw_text_centered(rgba, WIDTH, &wrapped, y, DETAIL_SCALE, MUTED);
            y += DETAIL_STEP;
        }
    }
}

/// Draws a mode strip over a copy of the current phone frame.
pub fn draw_banner(rgba: &mut [u8], text: &str) {
    let height = 38;
    let top = HEIGHT - height;
    fill_rect(rgba, WIDTH, 0, top, WIDTH, height, BACKGROUND);
    fill_rect(rgba, WIDTH, 0, top, WIDTH, 2, ACCENT);
    draw_text(rgba, WIDTH, text, 14, top + 12, 2, TEXT);
}

/// Draws the touch cursor ring and centre dot in opaque white over a dark outline.
pub fn draw_cursor(rgba: &mut [u8], x: u16, y: u16) {
    const REACH: i32 = 14;
    let cx = i32::from(x);
    let cy = i32::from(y);
    for dy in -REACH..=REACH {
        for dx in -REACH..=REACH {
            let px = cx + dx;
            let py = cy + dy;
            if px < 0 || py < 0 || px as usize >= WIDTH || py as usize >= HEIGHT {
                continue;
            }
            let distance = ((dx * dx + dy * dy) as f32).sqrt();
            let white = distance <= 2.0 || (distance - 9.5).abs() <= 1.4;
            let outline = distance <= 3.6 || (distance - 11.8).abs() <= 1.7;
            if !white && !outline {
                continue;
            }
            let colour = if white {
                [255, 255, 255, 255]
            } else {
                [0, 0, 0, 255]
            };
            let at = (py as usize * WIDTH + px as usize) * 4;
            rgba[at..at + 4].copy_from_slice(&colour);
        }
    }
}

pub fn wrap(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let word_len = word.chars().count();
        if word_len > max_chars {
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
            }
            let mut rest: Vec<char> = word.chars().collect();
            while rest.len() > max_chars {
                let split = rest[..max_chars]
                    .iter()
                    .rposition(|&ch| ch == '/')
                    .map(|at| at + 1)
                    .filter(|&at| at > 0)
                    .unwrap_or(max_chars);
                lines.push(rest.drain(..split).collect());
            }
            current = rest.into_iter().collect();
        } else if current.is_empty() {
            current.push_str(word);
        } else if current.chars().count() + 1 + word_len <= max_chars {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(std::mem::take(&mut current));
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn blit(dst: &mut [u8], dst_width: usize, src: &[u8], src_width: usize, x: usize, y: usize) {
    let src_height = src.len() / (src_width * 4);
    for row in 0..src_height {
        let to_row = y + row;
        if to_row >= HEIGHT || x >= WIDTH {
            break;
        }
        let copy_pixels = src_width.min(WIDTH - x);
        let dst_at = (to_row * dst_width + x) * 4;
        let src_at = row * src_width * 4;
        for px in 0..copy_pixels {
            let s = &src[src_at + px * 4..src_at + px * 4 + 4];
            let d = &mut dst[dst_at + px * 4..dst_at + px * 4 + 4];
            let alpha = u32::from(s[3]);
            if alpha == 255 {
                d.copy_from_slice(s);
            } else if alpha > 0 {
                for channel in 0..3 {
                    d[channel] = ((u32::from(s[channel]) * alpha
                        + u32::from(d[channel]) * (255 - alpha))
                        / 255) as u8;
                }
            }
        }
    }
}

fn draw_text_centered(
    rgba: &mut [u8],
    width: usize,
    text: &str,
    y: usize,
    scale: usize,
    colour: [u8; 4],
) {
    let text_width = text.chars().count() * 6 * scale;
    let x = width.saturating_sub(text_width) / 2;
    draw_text(rgba, width, text, x, y, scale, colour);
}

fn draw_text(
    rgba: &mut [u8],
    width: usize,
    text: &str,
    x: usize,
    y: usize,
    scale: usize,
    colour: [u8; 4],
) {
    for (index, ch) in text.chars().enumerate() {
        let glyph = font::glyph(ch);
        for (row, bits) in glyph.into_iter().enumerate() {
            for col in 0..5 {
                if bits & (16 >> col) != 0 {
                    fill_rect(
                        rgba,
                        width,
                        x + (index * 6 + col) * scale,
                        y + row * scale,
                        scale,
                        scale,
                        colour,
                    );
                }
            }
        }
    }
}

fn fill_rect(
    rgba: &mut [u8],
    width: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    colour: [u8; 4],
) {
    if x >= width || y >= HEIGHT {
        return;
    }
    let w = w.min(width - x);
    let h = h.min(HEIGHT - y);
    for row in y..y + h {
        let start = (row * width + x) * 4;
        for pixel in rgba[start..start + w * 4].as_chunks_mut::<4>().0 {
            *pixel = colour;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_page_has_only_a_centered_logo() {
        let mut buffer = vec![255u8; BUFFER_LEN];
        paint_logo(&mut buffer, &icon::render());
        assert!(buffer.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        let pixel = |x: usize, y: usize| -> [u8; 4] {
            let at = (y * WIDTH + x) * 4;
            buffer[at..at + 4].try_into().unwrap()
        };
        assert_eq!(pixel(0, 0), BACKGROUND);
        assert_eq!(pixel(WIDTH - 1, HEIGHT - 1), BACKGROUND);
        assert_ne!(pixel(WIDTH / 2, HEIGHT / 2), BACKGROUND);
    }

    #[test]
    fn status_page_fills_the_buffer_with_opaque_pixels() {
        let mut buffer = vec![0u8; BUFFER_LEN];
        paint_status(
            &mut buffer,
            &icon::render(),
            "TikTok APK not found",
            &["Put tiktok.apk in the mod data folder.".to_string()],
        );
        let chunks = buffer.as_chunks::<4>().0;
        assert!(chunks.iter().all(|p| p[3] == 255));
        let pixels = BUFFER_LEN / 4;
        let background = chunks.iter().filter(|p| p[..3] == BACKGROUND[..3]).count();
        assert!(background > pixels * 3 / 4);
    }

    #[test]
    fn banner_overwrites_the_bottom_strip() {
        let mut buffer = vec![255u8; BUFFER_LEN];
        draw_banner(&mut buffer, "Text mode: Tab or Y to leave");
        let pixel = |x: usize, y: usize| -> [u8; 4] {
            let at = (y * WIDTH + x) * 4;
            buffer[at..at + 4].try_into().unwrap()
        };
        let top = HEIGHT - 38;
        assert_eq!(pixel(0, top), ACCENT);
        assert_eq!(pixel(0, top + 10), BACKGROUND);
        assert_eq!(pixel(0, top - 1), [255, 255, 255, 255]);
    }

    #[test]
    fn cursor_draws_a_contrasting_ring() {
        let mut buffer = vec![128u8; BUFFER_LEN];
        draw_cursor(&mut buffer, 256, 512);
        let pixel = |x: usize, y: usize| -> [u8; 4] {
            let at = (y * WIDTH + x) * 4;
            buffer[at..at + 4].try_into().unwrap()
        };
        assert_eq!(pixel(256, 512), [255, 255, 255, 255]);
        assert_eq!(pixel(256 + 10, 512)[0], 255);
        assert_eq!(pixel(256 + 12, 512)[0], 0);
        assert_eq!(pixel(256 + 20, 512), [128, 128, 128, 128]);
        draw_cursor(&mut buffer, 1, 1);
    }

    #[test]
    fn wraps_words_and_long_paths() {
        assert_eq!(wrap("one two three", 7), vec!["one two", "three"]);
        let long = "a".repeat(25);
        let lines = wrap(&long, 10);
        assert_eq!(lines.len(), 3);
        assert!(lines.iter().all(|line| line.chars().count() <= 10));
        assert_eq!(wrap("", 10), Vec::<String>::new());
        let path = "/home/user/.local/share/PengVIn/mods/data/tiktok";
        let lines = wrap(path, 30);
        assert!(lines.iter().all(|line| line.chars().count() <= 30));
        assert!(
            lines
                .iter()
                .all(|line| line.ends_with('/') || line == lines.last().unwrap())
        );
    }
}
