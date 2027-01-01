//! In-game HUD key prompts shown while the TikTok tile is open.

use pengvin_mod::overlay::Overlay;

const POINTER: &[(&str, &str)] = &[
    ("PILIH", "Enter"),
    ("SERET", "LMB"),
    ("GULIR", "Wheel"),
    ("GESER", "F8"),
    ("KETIK", "Tab"),
    ("KEMBALI", "Esc"),
    ("KELUAR", "MMB"),
];

const TEXT: &[(&str, &str)] = &[("KIRIM", "Enter"), ("HAPUS", "Bksp"), ("SELESAI", "Tab")];

/// Draws the prompt list at the right side of the phone, in the game's HUD font and
/// Indonesian wording. Uses the keyboard/mouse names shown in the PengVIn hotkey list.
pub(crate) fn draw(surface: &Overlay, text_mode: bool) {
    let prompts = if text_mode { TEXT } else { POINTER };
    let px = (surface.height / 1080.0).max(0.25);
    let label_scale = surface.text_scale(0.0225);
    let key_scale = surface.text_scale(0.0185);
    let label_height = surface.measure("PILIH", label_scale).1;
    let badge_height = (label_height + 9.0 * px).max(30.0 * px);
    let row_gap = 14.0 * px;
    let pitch = badge_height + row_gap;
    let total = badge_height + pitch * (prompts.len().saturating_sub(1) as f32);
    let top = ((surface.height - total) * 0.5).max(24.0 * px);
    let right = surface.width - 44.0 * px;
    let gap = 10.0 * px;

    let max_badge_width = prompts
        .iter()
        .map(|&(_, key)| {
            let (width, _) = surface.measure(key, key_scale);
            (width + 16.0 * px).max(badge_height)
        })
        .fold(badge_height, f32::max);
    let label_right = right - max_badge_width - gap;
    let shadow = [0.0, 0.0, 0.0, 0.82];
    let white = [1.0, 1.0, 1.0, 1.0];
    let ink = [0.07, 0.07, 0.08, 1.0];

    for (index, &(label, key)) in prompts.iter().enumerate() {
        let y = top + index as f32 * pitch;
        let (_, text_height) = surface.measure(label, label_scale);
        let label_y = y + (badge_height - text_height) * 0.5;
        for (dx, dy) in [
            (-1.5 * px, -1.5 * px),
            (1.5 * px, -1.5 * px),
            (-1.5 * px, 1.5 * px),
            (1.5 * px, 1.5 * px),
        ] {
            surface.text(
                label_right + dx,
                label_y + dy,
                label,
                label_scale,
                shadow,
                2,
            );
        }
        surface.text(label_right, label_y, label, label_scale, white, 2);

        let (key_width, key_height) = surface.measure(key, key_scale);
        let badge_width = (key_width + 16.0 * px).max(badge_height);
        let badge_x = right - badge_width;
        let radius = (badge_height * 0.26).min(9.0 * px);
        surface.rect(
            badge_x + 2.0 * px,
            y + 2.5 * px,
            badge_width,
            badge_height,
            shadow,
            radius,
        );
        surface.rect(badge_x, y, badge_width, badge_height, white, radius);
        surface.text(
            badge_x + badge_width * 0.5,
            y + (badge_height - key_height) * 0.5,
            key,
            key_scale,
            ink,
            1,
        );
    }
}
