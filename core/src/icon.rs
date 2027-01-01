//! Phone tile icon: a white music note with cyan and red offset edges on a dark rounded square.

/// Icon side in RGBA pixels.
pub const SIZE: u32 = 128;

const BACKGROUND: [f32; 3] = [10.0, 12.0, 16.0];
const WHITE: [f32; 3] = [255.0, 255.0, 255.0];
const CYAN: [f32; 3] = [37.0, 244.0, 238.0];
const RED: [f32; 3] = [254.0, 44.0, 85.0];

pub fn render() -> Vec<u8> {
    let side = SIZE as usize;
    let mut rgba = vec![0u8; side * side * 4];
    for py in 0..side {
        for px in 0..side {
            let x = px as f32 + 0.5;
            let y = py as f32 + 0.5;
            let base = coverage(rounded_rect(x, y, 0.0, 0.0, 128.0, 128.0, 28.0));
            if base <= 0.0 {
                continue;
            }
            let mut colour = BACKGROUND;
            blend(&mut colour, CYAN, coverage(note(x + 3.0, y)));
            blend(&mut colour, RED, coverage(note(x - 3.0, y)));
            blend(&mut colour, WHITE, coverage(note(x, y)));
            let at = (py * side + px) * 4;
            rgba[at] = colour[0].round() as u8;
            rgba[at + 1] = colour[1].round() as u8;
            rgba[at + 2] = colour[2].round() as u8;
            rgba[at + 3] = (base * 255.0).round() as u8;
        }
    }
    rgba
}

fn note(x: f32, y: f32) -> f32 {
    let head = circle(x, y, 52.0, 88.0, 17.0);
    let stem = capsule(x, y, 76.0, 34.0, 76.0, 86.0, 6.0);
    let flag_top = capsule(x, y, 78.0, 33.0, 100.0, 43.0, 5.5);
    let flag_tail = capsule(x, y, 100.0, 43.0, 104.0, 62.0, 4.5);
    head.min(stem).min(flag_top).min(flag_tail)
}

fn circle(x: f32, y: f32, cx: f32, cy: f32, radius: f32) -> f32 {
    (x - cx).hypot(y - cy) - radius
}

fn capsule(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32, radius: f32) -> f32 {
    let pax = x - ax;
    let pay = y - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay)).clamp(0.0, 1.0);
    (pax - bax * h).hypot(pay - bay * h) - radius
}

fn rounded_rect(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) -> f32 {
    let cx = (x0 + x1) / 2.0;
    let cy = (y0 + y1) / 2.0;
    let qx = (x - cx).abs() - ((x1 - x0) / 2.0 - radius);
    let qy = (y - cy).abs() - ((y1 - y0) / 2.0 - radius);
    let outside = qx.max(0.0).hypot(qy.max(0.0));
    outside + qx.max(qy).min(0.0) - radius
}

fn coverage(sdf: f32) -> f32 {
    (0.5 - sdf).clamp(0.0, 1.0)
}

fn blend(dst: &mut [f32; 3], src: [f32; 3], alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    for i in 0..3 {
        dst[i] = dst[i] * (1.0 - alpha) + src[i] * alpha;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_an_opaque_rounded_square_with_a_note() {
        let pixels = render();
        assert_eq!(pixels.len(), (SIZE * SIZE * 4) as usize);
        let at = |x: u32, y: u32| -> [u8; 4] {
            let p = ((y * SIZE + x) * 4) as usize;
            pixels[p..p + 4].try_into().unwrap()
        };
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(SIZE - 1, SIZE - 1)[3], 0);
        assert_eq!(at(64, 64)[3], 255);
        let note_pixels = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0] > 200 && p[1] > 200 && p[2] > 200)
            .count();
        assert!(note_pixels > 500);
    }
}
