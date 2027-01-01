//! TikTok phone tile icon: TikTok Lite's launcher icon at 128 px RGBA, clipped round for the
//! GTA VI phone grid.

/// Icon side in RGBA pixels.
pub const SIZE: u32 = 128;

const ICON: &[u8] = include_bytes!("../assets/tiktok_icon.rgba");

pub fn render() -> Vec<u8> {
    ICON.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_the_app_icon() {
        let pixels = render();
        assert_eq!(pixels.len(), (SIZE * SIZE * 4) as usize);
        let at = |x: u32, y: u32| -> [u8; 4] {
            let p = ((y * SIZE + x) * 4) as usize;
            pixels[p..p + 4].try_into().unwrap()
        };
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(SIZE - 1, SIZE - 1)[3], 0);
        assert_eq!(at(SIZE - 1, 0)[3], 0);
        assert_eq!(at(0, SIZE - 1)[3], 0);
        assert_eq!(at(64, 0)[3], 255);
        assert_eq!(at(0, 64)[3], 255);
        assert_eq!(at(64, 64)[3], 255);
        let (mut white, mut red, mut cyan) = (0, 0, 0);
        for pixel in pixels.as_chunks::<4>().0 {
            let [r, g, b, a] = *pixel;
            if a < 100 {
                continue;
            }
            if r > 200 && g > 200 && b > 200 {
                white += 1;
            }
            if r > 180 && g < 110 && b < 160 {
                red += 1;
            }
            if r < 110 && g > 170 && b > 170 {
                cyan += 1;
            }
        }
        assert!(white > 1000);
        assert!(red > 200);
        assert!(cyan > 200);
    }
}
