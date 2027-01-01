//! Native-style HUD key prompts shown while the TikTok tile is open.

use std::sync::Mutex;

use pengvin_mod::input::PadVendor;
use pengvin_mod::overlay::Overlay;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Face {
    Accept,
    Back,
    Second,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shoulder {
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dpad {
    All,
    UpDown,
    LeftRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Key(&'static str),
    Face(Face),
    Shoulder(Shoulder),
    Dpad(Dpad),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Prompt {
    label: &'static str,
    marks: &'static [Mark],
}

const KEYBOARD: &[Prompt] = &[
    Prompt {
        label: "SELECT",
        marks: &[Mark::Key("Enter")],
    },
    Prompt {
        label: "DRAG",
        marks: &[Mark::Key("LMB")],
    },
    Prompt {
        label: "SCROLL",
        marks: &[Mark::Key("Wheel")],
    },
    Prompt {
        label: "SWIPE",
        marks: &[Mark::Key("F8")],
    },
    Prompt {
        label: "TYPE",
        marks: &[Mark::Key("Tab")],
    },
    Prompt {
        label: "BACK",
        marks: &[Mark::Key("Esc")],
    },
    Prompt {
        label: "CLOSE",
        marks: &[Mark::Key("MMB")],
    },
];

const KEYBOARD_TEXT: &[Prompt] = &[
    Prompt {
        label: "SUBMIT",
        marks: &[Mark::Key("Enter")],
    },
    Prompt {
        label: "DELETE",
        marks: &[Mark::Key("Bksp")],
    },
    Prompt {
        label: "DONE",
        marks: &[Mark::Key("Tab")],
    },
];

const PAD_POINTER: &[Prompt] = &[
    Prompt {
        label: "MOVE",
        marks: &[Mark::Dpad(Dpad::All)],
    },
    Prompt {
        label: "SELECT",
        marks: &[Mark::Face(Face::Accept)],
    },
    Prompt {
        label: "SWIPE",
        marks: &[Mark::Shoulder(Shoulder::Right)],
    },
    Prompt {
        label: "TYPE",
        marks: &[Mark::Face(Face::Second)],
    },
    Prompt {
        label: "BACK",
        marks: &[Mark::Face(Face::Back)],
    },
    Prompt {
        label: "CLOSE",
        marks: &[Mark::Face(Face::Back), Mark::Face(Face::Back)],
    },
];

const PAD_SWIPE: &[Prompt] = &[
    Prompt {
        label: "VIDEO",
        marks: &[Mark::Dpad(Dpad::UpDown)],
    },
    Prompt {
        label: "SELECT",
        marks: &[Mark::Face(Face::Accept)],
    },
    Prompt {
        label: "SWIPE",
        marks: &[Mark::Shoulder(Shoulder::Right)],
    },
    Prompt {
        label: "TYPE",
        marks: &[Mark::Face(Face::Second)],
    },
    Prompt {
        label: "BACK",
        marks: &[Mark::Face(Face::Back)],
    },
    Prompt {
        label: "CLOSE",
        marks: &[Mark::Face(Face::Back), Mark::Face(Face::Back)],
    },
];

const PAD_TEXT: &[Prompt] = &[
    Prompt {
        label: "SUBMIT",
        marks: &[Mark::Face(Face::Accept)],
    },
    Prompt {
        label: "DELETE",
        marks: &[Mark::Face(Face::Back)],
    },
    Prompt {
        label: "CURSOR",
        marks: &[Mark::Dpad(Dpad::LeftRight)],
    },
    Prompt {
        label: "DONE",
        marks: &[Mark::Face(Face::Second)],
    },
];

#[derive(Clone, Copy)]
struct Scales {
    height: f32,
    label: f32,
    key: f32,
    face: f32,
}

type MeasureEntry = (&'static str, u32, (f32, f32));

static SCALES: Mutex<Option<Scales>> = Mutex::new(None);
static MEASURES: Mutex<Vec<MeasureEntry>> = Mutex::new(Vec::new());

fn measure(surface: &Overlay, text: &'static str, scale: f32) -> (f32, f32) {
    let bits = scale.to_bits();
    let mut cache = MEASURES.lock().unwrap_or_else(|error| error.into_inner());
    if let Some((_, _, size)) = cache
        .iter()
        .find(|(cached, cached_scale, _)| *cached == text && *cached_scale == bits)
    {
        return *size;
    }
    let size = surface.measure(text, scale);
    cache.push((text, bits, size));
    size
}

fn scales(surface: &Overlay) -> Scales {
    let mut cache = SCALES.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(scales) = *cache
        && (scales.height - surface.height).abs() < 0.5
    {
        return scales;
    }
    let scales = Scales {
        height: surface.height,
        label: surface.text_scale(0.0232),
        key: surface.text_scale(0.0138),
        face: surface.text_scale(0.0178),
    };
    *cache = Some(scales);
    scales
}

struct DrawCtx<'a> {
    surface: &'a Overlay,
    vendor: PadVendor,
    scales: Scales,
    u: f32,
}

fn rows(pad: bool, text_mode: bool, swipe_mode: bool) -> &'static [Prompt] {
    match (pad, text_mode, swipe_mode) {
        (true, true, _) => PAD_TEXT,
        (true, false, true) => PAD_SWIPE,
        (true, false, false) => PAD_POINTER,
        (false, true, _) => KEYBOARD_TEXT,
        (false, false, _) => KEYBOARD,
    }
}

fn face_label(vendor: PadVendor, face: Face) -> &'static str {
    match (vendor, face) {
        (PadVendor::Switch, Face::Accept) => "B",
        (PadVendor::Switch, Face::Back) => "A",
        (PadVendor::Switch, Face::Second) => "X",
        (_, Face::Accept) => "A",
        (_, Face::Back) => "B",
        (_, Face::Second) => "Y",
    }
}

fn shoulder_label(vendor: PadVendor) -> &'static str {
    match vendor {
        PadVendor::PlayStation => "R1",
        PadVendor::Switch => "R",
        PadVendor::Xbox | PadVendor::Generic => "RB",
    }
}

fn mark_half_width(
    surface: &Overlay,
    mark: Mark,
    scales: Scales,
    vendor: PadVendor,
    u: f32,
) -> f32 {
    let full = 20.0 * u;
    match mark {
        Mark::Key(text) => {
            let (width, _) = measure(surface, text, scales.key);
            (width * 0.5 + 8.0 * u + 1.85 * u).max(full)
        }
        Mark::Shoulder(_) => {
            let (width, _) = measure(surface, shoulder_label(vendor), scales.key);
            (width * 0.5 + 8.0 * u + 1.85 * u).max(full)
        }
        Mark::Face(_) | Mark::Dpad(_) => full,
    }
}

fn outlined_text(
    surface: &Overlay,
    x: f32,
    y: f32,
    text: &str,
    scale: f32,
    align: i32,
    outline: f32,
) {
    const DIRECTIONS: [(f32, f32); 8] = [
        (-1.0, 0.0),
        (1.0, 0.0),
        (0.0, -1.0),
        (0.0, 1.0),
        (-0.707, -0.707),
        (0.707, -0.707),
        (-0.707, 0.707),
        (0.707, 0.707),
    ];
    for (dx, dy) in DIRECTIONS {
        surface.text(
            x + dx * outline,
            y + dy * outline,
            text,
            scale,
            [0.0, 0.0, 0.0, 1.0],
            align,
        );
    }
    surface.text(x, y, text, scale, [1.0, 1.0, 1.0, 1.0], align);
}

fn keycap(
    ctx: &DrawCtx<'_>,
    cx: f32,
    cy: f32,
    half_width: f32,
    half_height: f32,
    text: &'static str,
) {
    let surface = ctx.surface;
    let u = ctx.u;
    let scale = ctx.scales.key;
    let ring = 1.85 * u;
    let black = [0.0, 0.0, 0.0, 1.0];
    let white = [1.0, 1.0, 1.0, 1.0];
    let outer_radius = 6.4 * u + ring;
    surface.rect(
        cx - half_width,
        cy - half_height,
        half_width * 2.0,
        half_height * 2.0,
        black,
        outer_radius,
    );
    surface.rect(
        cx - half_width + ring,
        cy - half_height + ring,
        (half_width - ring) * 2.0,
        (half_height - ring) * 2.0,
        white,
        (outer_radius - ring).max(0.0),
    );
    let (_, height) = measure(surface, text, scale);
    surface.text(cx, cy - height * 0.5, text, scale, black, 1);
}

fn disc(surface: &Overlay, cx: f32, cy: f32, u: f32) {
    surface.circle(cx, cy, (18.15 + 1.85) * u, [0.0, 0.0, 0.0, 1.0], 0.0);
    surface.circle(cx, cy, 18.15 * u, [1.0, 1.0, 1.0, 1.0], 0.0);
}

fn playstation_face(surface: &Overlay, face: Face, cx: f32, cy: f32, u: f32) {
    let black = [0.0, 0.0, 0.0, 1.0];
    let white = [1.0, 1.0, 1.0, 1.0];
    match face {
        Face::Accept => {
            let a = 10.6 * u;
            let thickness = 2.86 * u;
            surface.line(cx - a, cy - a, cx + a, cy + a, black, thickness);
            surface.line(cx - a, cy + a, cx + a, cy - a, black, thickness);
        }
        Face::Back => {
            surface.circle(cx, cy, 12.4 * u, black, 0.0);
            surface.circle(cx, cy, 8.75 * u, white, 0.0);
        }
        Face::Second => {
            let a = 13.1 * u;
            let top = cy - 13.2 * u;
            let bottom = cy + 9.4 * u;
            surface.triangle(cx, top, cx + a, bottom, cx - a, bottom, black);
            let inner_top = cy - 5.62 * u;
            let inner_bottom = cy + 5.65 * u;
            let inner_a = 6.53 * u;
            surface.triangle(
                cx,
                inner_top,
                cx + inner_a,
                inner_bottom,
                cx - inner_a,
                inner_bottom,
                white,
            );
        }
    }
}

struct DpadPart {
    rect: [f32; 4],
    tri: [(f32, f32); 3],
}

fn dpad_geometry(cx: f32, cy: f32, dx: f32, dy: f32, u: f32, grow: f32) -> DpadPart {
    let inner = (4.2 * u - grow).max(0.0);
    let base = 12.2 * u + grow * 0.4;
    let far = 18.15 * u + grow;
    let shaft = 2.7 * u + grow;
    let head = 6.3 * u + grow;
    let rect = if dx == 0.0 {
        let y0 = cy + dy * inner;
        let y1 = cy + dy * base;
        [cx - shaft, y0.min(y1), shaft * 2.0, (y1 - y0).abs()]
    } else {
        let x0 = cx + dx * inner;
        let x1 = cx + dx * base;
        [x0.min(x1), cy - shaft, (x1 - x0).abs(), shaft * 2.0]
    };
    let (px, py) = (-dy, dx);
    let bx = cx + dx * base;
    let by = cy + dy * base;
    let tri = [
        (cx + dx * far, cy + dy * far),
        (bx + px * head, by + py * head),
        (bx - px * head, by - py * head),
    ];
    DpadPart { rect, tri }
}

fn dpad(surface: &Overlay, kind: Dpad, cx: f32, cy: f32, u: f32) {
    let black = [0.0, 0.0, 0.0, 1.0];
    let white = [1.0, 1.0, 1.0, 1.0];
    let grey = [0.55, 0.55, 0.55, 1.0];
    let directions = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)];
    let colors = match kind {
        Dpad::All => [white, white, white, white],
        Dpad::UpDown => [white, grey, white, grey],
        Dpad::LeftRight => [grey, white, grey, white],
    };
    let ring = 1.85 * u;
    for (dx, dy) in directions {
        let part = dpad_geometry(cx, cy, dx, dy, u, ring);
        surface.rect(
            part.rect[0],
            part.rect[1],
            part.rect[2],
            part.rect[3],
            black,
            0.0,
        );
        surface.triangle(
            part.tri[0].0,
            part.tri[0].1,
            part.tri[1].0,
            part.tri[1].1,
            part.tri[2].0,
            part.tri[2].1,
            black,
        );
    }
    for ((dx, dy), color) in directions.into_iter().zip(colors) {
        let part = dpad_geometry(cx, cy, dx, dy, u, 0.0);
        surface.rect(
            part.rect[0],
            part.rect[1],
            part.rect[2],
            part.rect[3],
            color,
            0.0,
        );
        surface.triangle(
            part.tri[0].0,
            part.tri[0].1,
            part.tri[1].0,
            part.tri[1].1,
            part.tri[2].0,
            part.tri[2].1,
            color,
        );
    }
}

fn draw_mark(ctx: &DrawCtx<'_>, mark: Mark, cx: f32, cy: f32, half_width: f32) {
    let surface = ctx.surface;
    let u = ctx.u;
    let ring = 1.85 * u;
    match mark {
        Mark::Key(text) => keycap(ctx, cx, cy, half_width, 20.0 * u, text),
        Mark::Shoulder(_) => keycap(
            ctx,
            cx,
            cy,
            half_width,
            13.0 * u + ring,
            shoulder_label(ctx.vendor),
        ),
        Mark::Face(face) => {
            disc(surface, cx, cy, u);
            if ctx.vendor == PadVendor::PlayStation {
                playstation_face(surface, face, cx, cy, u);
            } else {
                let label = face_label(ctx.vendor, face);
                let (_, height) = measure(surface, label, ctx.scales.face);
                surface.text(
                    cx,
                    cy - height * 0.5,
                    label,
                    ctx.scales.face,
                    [0.0, 0.0, 0.0, 1.0],
                    1,
                );
            }
        }
        Mark::Dpad(kind) => dpad(surface, kind, cx, cy, u),
    }
}

/// Draws the native-style prompt column at the bottom right of the HUD.
pub(crate) fn draw(
    surface: &Overlay,
    text_mode: bool,
    swipe_mode: bool,
    pad: bool,
    vendor: PadVendor,
) {
    let prompt_rows = rows(pad, text_mode, swipe_mode);
    let u = (surface.height / 1440.0).max(0.25);
    let scales = scales(surface);
    let ctx = DrawCtx {
        surface,
        vendor,
        scales,
        u,
    };
    let spacing = 5.5 * u;
    let right_edge = (surface.width - 51.4 * u).max(0.0);
    let pitch = 69.47 * u;
    // Leave the title's own three prompt rows at the bottom right visible and unobstructed.
    const TITLE_PROMPT_ROWS: f32 = 3.0;
    let bottom =
        (surface.height - 57.0 * u - (TITLE_PROMPT_ROWS - 1.0) * pitch - 54.0 * u).max(0.0);
    let gap = 14.9 * u;
    let outline = 2.25 * u;

    for (index, prompt) in prompt_rows.iter().enumerate() {
        let row_y = bottom - (prompt_rows.len() - 1 - index) as f32 * pitch;
        let mut total = 0.0;
        for &mark in prompt.marks {
            total += 2.0 * mark_half_width(surface, mark, scales, vendor, u);
        }
        if prompt.marks.len() > 1 {
            total += spacing * (prompt.marks.len() - 1) as f32;
        }
        let left = right_edge - total;
        let mut x = left;
        for &mark in prompt.marks {
            let half = mark_half_width(surface, mark, scales, vendor, u);
            let cx = x + half;
            draw_mark(&ctx, mark, cx, row_y, half);
            x += half * 2.0 + spacing;
        }
        let (_, label_height) = measure(surface, prompt.label, scales.label);
        outlined_text(
            surface,
            left - gap,
            row_y - label_height * 0.5,
            prompt.label,
            scales.label,
            2,
            outline,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_follow_mode_and_input_source() {
        assert_eq!(rows(false, false, false)[0].label, "SELECT");
        assert_eq!(rows(false, true, false)[0].label, "SUBMIT");
        assert_eq!(rows(true, false, false)[0].label, "MOVE");
        assert_eq!(rows(true, false, true)[0].label, "VIDEO");
        assert_eq!(rows(true, true, false)[0].label, "SUBMIT");
        assert_eq!(
            rows(true, false, true)[0].marks,
            &[Mark::Dpad(Dpad::UpDown)]
        );
        assert_eq!(face_label(PadVendor::Switch, Face::Accept), "B");
        assert_eq!(shoulder_label(PadVendor::PlayStation), "R1");
    }
}
