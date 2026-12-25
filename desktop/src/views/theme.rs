//! The app's colours: quiet greys, coral for what to press, and small touches of six pens.
//! A topic keeps the same pen everywhere.

use rune::{Color, El, Icon, col, el, icon, oklch, row, text};
use rune_kit::{CheckboxColors, Kit, SwitchLook};

/// One pen: a pale wash to put text on, the ink to write on it with, and the pen's own colour.
#[derive(Clone, Copy)]
pub struct Pen {
    pub wash: Color,
    pub ink: Color,
    pub solid: Color,
}

pub const YELLOW: usize = 0;
pub const MINT: usize = 1;
pub const SKY: usize = 2;
pub const PINK: usize = 3;
pub const LILAC: usize = 4;

/// Hue and strength of each pen. Yellow only looks yellow when it is light and strong.
/// The last has no name of its own: only topics get it.
const PENS: [(f32, f32); 6] = [(88.0, 0.85), (160.0, 1.0), (232.0, 0.9), (355.0, 0.95), (300.0, 0.95), (55.0, 1.05)];

pub fn pen(k: &Kit, i: usize) -> Pen {
    let (h, c) = PENS[i % PENS.len()];
    if k.dark {
        // A dark yellow is a muddy green, so its wash leans to amber.
        let wash = if i % PENS.len() == YELLOW { oklch(0.36, 0.05, 80.0) } else { oklch(0.34, 0.06 * c, h) };
        Pen { wash, ink: oklch(0.92, 0.06 * c, h), solid: oklch(0.82, 0.13 * c, h) }
    } else {
        let light = if i % PENS.len() == YELLOW { 0.9 } else { 0.82 };
        Pen { wash: oklch(0.95, 0.055 * c, h), ink: oklch(0.38, 0.08 * c, h), solid: oklch(light, 0.13 * c, h) }
    }
}

/// The pen for a name, the same every time the app runs. Never yellow: that one is for
/// saved stars and stopped jobs, and spread over a library it takes over the page.
pub fn pen_for(k: &Kit, name: &str) -> Pen {
    pen(k, pen_index(name))
}

fn pen_index(name: &str) -> usize {
    let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    1 + ((hash >> 32) % (PENS.len() as u64 - 1)) as usize
}

pub fn kit(dark: bool) -> Kit {
    let mut k = Kit::neutral(dark);
    let coral = oklch(0.74, 0.17, 27.0);
    let on_coral = oklch(0.2, 0.05, 20.0);
    let c = &mut k.c;
    // Main buttons.
    c.bg_contrast = coral;
    c.bg_icon_button_contrast = coral;
    c.text_contrast = on_coral;
    c.icon_contrast = on_coral;
    c.submit_fg = on_coral;
    c.submit_icon = on_coral;
    c.bg_accent = if dark { coral } else { oklch(0.65, 0.2, 27.0) };
    c.icon_accent = c.bg_accent;
    if dark {
        let ink = |l: f32| oklch(l, 0.03, 285.0);
        c.page = ink(0.17);
        c.bg_deep = c.page;
        c.bg_base = ink(0.215);
        c.layer_01 = ink(0.255);
        c.bg_button_neutral = ink(0.29);
        c.surface_raised = c.bg_base;
        c.surface_raised_base = c.bg_base;
        c.text_accent = oklch(0.8, 0.11, 240.0);
    } else {
        c.page = oklch(0.955, 0.006, 285.0);
        c.bg_deep = c.page;
        c.layer_01 = oklch(0.975, 0.004, 285.0);
        c.text_base = oklch(0.23, 0.03, 285.0);
        c.text_strong = c.text_base;
        c.icon_base = c.text_base;
        c.text_accent = oklch(0.5, 0.17, 258.0);
    }
    c.border_focus = c.text_accent;
    c.border_active = c.text_accent;
    if dark {
        // The kit's own outline for text boxes all but vanishes on this page.
        let outline = rune::Shadow { x: 0.0, y: 0.0, blur: 0.0, spread: 1.0, color: Color::WHITE.alpha(0.2), inset: false };
        k.elevation = k.elevation.with_input(vec![outline]);
    }
    k.radius.sm = 6.0;
    k.radius.md = 9.0;
    k.radius.lg = 14.0;
    k.radius.xl = 18.0;
    // The built-in "off" track is nearly the page's own colour.
    k.metrics.switch_look = Some(SwitchLook { track_border: 1.0, track_border_off: k.c.text_faint, ..SwitchLook::kit(&k) });
    // A ticked box is coral like the main buttons; the built-in one is grey on grey.
    k.metrics.checkbox = Some(CheckboxColors {
        fill: k.c.bg_contrast,
        border: k.c.bg_contrast,
        mark: k.c.icon_contrast,
        unchecked_border: Some(k.c.text_faint),
        radius: 5.0,
        ..CheckboxColors::kit(&k)
    });
    k
}

/// The kit for what sits on the frame around the page.
pub fn frame(k: &Kit) -> Kit {
    let mut f = k.clone();
    let c = &mut f.c;
    if k.dark {
        c.pressed = Color::WHITE.alpha(0.12);
        c.hover = Color::WHITE.alpha(0.07);
    } else {
        // The selected row is a white slip of paper.
        c.pressed = Color::WHITE;
        c.hover = Color::WHITE.alpha(0.6);
        c.text_muted = oklch(0.45, 0.02, 285.0);
        c.icon_muted = c.text_muted;
        c.text_faint = c.text_muted;
        c.icon_faint = c.text_muted;
    }
    f
}

/// A picture symbol on a rounded square of one pen's colour.
pub fn tile(k: &Kit, i: usize, glyph: &'static Icon, side: f32) -> El {
    let p = pen(k, i);
    el().size(side, side).center().radius(side * 0.3).fill(p.solid).child(icon(glyph, side * 0.52).color(on_solid()))
}

/// Dark ink that reads on every pen's solid colour, in both appearances.
pub fn on_solid() -> Color {
    oklch(0.24, 0.04, 285.0)
}

/// A small label in a pen's colours.
pub fn pill(k: &Kit, p: Pen, words: &str) -> El {
    row().px(8.0).h(20.0).items_center().radius(10.0).fill(p.wash).child(text(words.to_owned()).font(k.ty.small_medium).color(p.ink).truncate())
}

/// A small label that should be noticed: "New", "Up next".
pub fn tag(k: &Kit, words: &str) -> El {
    row().px(8.0).h(20.0).items_center().radius(10.0).fill(k.c.bg_contrast).child(text(words.to_owned()).font(k.ty.small_medium).color(k.c.text_contrast))
}

/// Three tilted cards, for a page with nothing on it yet.
pub fn pile(k: &Kit, glyph: &'static Icon) -> El {
    let card = |i: usize, x: f32, y: f32, turn: f32| {
        el().absolute(x, y).size(84.0, 64.0).radius(14.0).fill(pen(k, i).solid).rotate(turn)
    };
    col()
        .size(170.0, 108.0)
        .child(card(SKY, 8.0, 24.0, -0.22))
        .child(card(MINT, 78.0, 22.0, 0.2))
        .child(card(LILAC, 43.0, 14.0, -0.03).size(84.0, 72.0).center().child(icon(glyph, 32.0).color(on_solid())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_keeps_its_pen() {
        assert_eq!(pen_index("agent-harness"), pen_index("agent-harness"));
        let used: std::collections::HashSet<usize> = ["ai", "python", "design", "music", "history", "maths", "law", "biology", "startups", "rust", "food", "film"].map(pen_index).into();
        assert!(used.len() >= 4, "names share too few pens: {used:?}");
    }

    /// WCAG contrast, from each colour's luminance over an opaque background.
    fn contrast(a: Color, b: Color) -> f32 {
        let light = |c: Color| {
            let hex = c.hex();
            let part = |i: usize| {
                let v = f32::from(u8::from_str_radix(&hex.trim_start_matches('#')[i..i + 2], 16).unwrap()) / 255.0;
                if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * part(0) + 0.7152 * part(2) + 0.0722 * part(4)
        };
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_is_readable_on_every_colour() {
        for dark in [false, true] {
            let k = kit(dark);
            let f = frame(&k);
            let mut pairs = vec![
                ("button", k.c.text_contrast, k.c.bg_contrast),
                ("page", k.c.text_base, k.c.bg_base),
                ("link", k.c.text_accent, k.c.bg_base),
                ("sidebar", f.c.text_base, f.c.page),
            ];
            if !dark {
                pairs.push(("sidebar, quiet", f.c.text_muted, f.c.page));
            }
            for i in 0..PENS.len() {
                let p = pen(&k, i);
                pairs.push(("wash", p.ink, p.wash));
                pairs.push(("title on wash", k.c.text_base, p.wash));
                pairs.push(("solid", on_solid(), p.solid));
            }
            for (what, ink, under) in pairs {
                let got = contrast(ink, under);
                assert!(got >= 4.5, "{what} (dark: {dark}): {} on {} is {got:.2}", ink.hex(), under.hex());
            }
        }
    }
}
