//! Semantic design tokens from `DESIGN.md`.
//!
//! Components consume these names rather than raw values. Colors are stored as
//! `0xRRGGBB` so they can be compared directly with the design document; use
//! [`rgb`] to turn one into a gpui color.

use gpui::Rgba;

/// Surfaces and chrome colors.
pub mod surfaces {
    pub const PANEL: u32 = 0x0c0a07;
    pub const INSET: u32 = 0x120e08;
    pub const RAISED: u32 = 0x1b150b;
    pub const CHROME: u32 = 0x0a0805;
    pub const BORDER_BASE: u32 = 0x5d4f2e;
    pub const BORDER_SUBTLE: u32 = 0x3d331e;
    pub const BORDER_STRONG: u32 = 0x9a8350;
    pub const ACTION_GRADIENT_START: u32 = 0x3a2f1a;
    pub const ACTION_GRADIENT_END: u32 = 0x241c0f;
}

/// Text colors.
pub mod text {
    pub const BODY: u32 = 0xdcd2ba;
    pub const MUTED: u32 = 0xa39676;
    pub const ACCENT: u32 = 0xc8aa6d;
    pub const EMPHASIS: u32 = 0xecd9a4;
    pub const STRONG: u32 = 0xf6ebca;
    pub const MOD: u32 = 0xa8a8f8;
    pub const ERROR: u32 = 0xff9a8a;
}

/// Rarity and danger colors.
pub mod rarity {
    pub const RARE_PLATE: u32 = 0x3d3711;
    pub const RARE_TEXT: u32 = 0xffff77;
    pub const UNIQUE_PLATE: u32 = 0x43240f;
    pub const UNIQUE_TEXT: u32 = 0xe08040;
    pub const MAGIC_PLATE: u32 = 0x1f2350;
    pub const MAGIC_TEXT: u32 = 0x9a9aff;
}

/// Danger severity colors (always paired with the written severity).
pub mod danger {
    pub const SAFE: u32 = 0x8fe3a0;
    pub const CAUTION: u32 = 0xe8c98a;
    pub const DANGEROUS: u32 = 0xff9d5c;
    pub const DEADLY: u32 = 0xff7a7a;
}

/// Font stacks.
pub mod fonts {
    pub const BODY: &str = "\"Palatino Linotype\", Palatino, Georgia, \"Liberation Serif\", \"DejaVu Serif\", serif";
    pub const SMALLCAPS: &str =
        "\"Palatino Linotype\", Palatino, Georgia, \"Liberation Serif\", \"DejaVu Serif\", serif";
    pub const MONO: &str = "JetBrains Mono, monospace";
}

/// Type scale.
pub mod type_scale {
    pub const BODY_SIZE: f32 = 15.0;
    pub const BODY_LINE_HEIGHT: f32 = 1.4;
    pub const ITEM_NAME_SIZE: f32 = 20.0;
    pub const VERDICT_SIZE: f32 = 30.0;
    pub const REGULAR_WEIGHT: u16 = 400;
    pub const BOLD_WEIGHT: u16 = 700;
}

/// Shape, stroke, and layout sizes in logical pixels.
pub mod layout {
    pub const PANEL_WIDTH: f32 = 628.0;
    pub const PANEL_HEIGHT: f32 = 640.0;
    pub const RAIL_WIDTH: f32 = 108.0;
    pub const RADIUS: f32 = 0.0;
    pub const HAIRLINE: f32 = 1.0;
    pub const BRACKET_SIZE: f32 = 14.0;
    pub const BRACKET_INSET: f32 = 3.0;
}

/// Motion tokens.
pub mod motion {
    /// Loading-text opacity pulse period, in seconds.
    pub const PULSE_PERIOD_SECS: f32 = 1.2;
    /// Border/color transition duration, in milliseconds.
    pub const TRANSITION_FAST_MS: u32 = 150;
    /// Dim opacity for verdict, axis and listings during a requery.
    pub const BUSY_OPACITY: f32 = 0.45;
}

/// Convert a `0xRRGGBB` token to a gpui color.
pub fn rgb(hex: u32) -> Rgba {
    gpui::rgb(hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_and_chrome_tokens_match_design() {
        assert_eq!(surfaces::PANEL, 0x0c0a07);
        assert_eq!(surfaces::INSET, 0x120e08);
        assert_eq!(surfaces::RAISED, 0x1b150b);
        assert_eq!(surfaces::CHROME, 0x0a0805);
        assert_eq!(surfaces::BORDER_BASE, 0x5d4f2e);
        assert_eq!(surfaces::BORDER_SUBTLE, 0x3d331e);
        assert_eq!(surfaces::BORDER_STRONG, 0x9a8350);
        assert_eq!(surfaces::ACTION_GRADIENT_START, 0x3a2f1a);
        assert_eq!(surfaces::ACTION_GRADIENT_END, 0x241c0f);
    }

    #[test]
    fn text_tokens_match_design() {
        assert_eq!(text::BODY, 0xdcd2ba);
        assert_eq!(text::MUTED, 0xa39676);
        assert_eq!(text::ACCENT, 0xc8aa6d);
        assert_eq!(text::EMPHASIS, 0xecd9a4);
        assert_eq!(text::STRONG, 0xf6ebca);
        assert_eq!(text::MOD, 0xa8a8f8);
        assert_eq!(text::ERROR, 0xff9a8a);
    }

    #[test]
    fn rarity_and_danger_tokens_match_design() {
        assert_eq!(rarity::RARE_PLATE, 0x3d3711);
        assert_eq!(rarity::RARE_TEXT, 0xffff77);
        assert_eq!(rarity::UNIQUE_PLATE, 0x43240f);
        assert_eq!(rarity::UNIQUE_TEXT, 0xe08040);
        assert_eq!(rarity::MAGIC_PLATE, 0x1f2350);
        assert_eq!(rarity::MAGIC_TEXT, 0x9a9aff);
        assert_eq!(danger::SAFE, 0x8fe3a0);
        assert_eq!(danger::CAUTION, 0xe8c98a);
        assert_eq!(danger::DANGEROUS, 0xff9d5c);
        assert_eq!(danger::DEADLY, 0xff7a7a);
    }

    #[test]
    fn typography_tokens_match_design() {
        assert_eq!(
            fonts::BODY,
            "\"Palatino Linotype\", Palatino, Georgia, \"Liberation Serif\", \"DejaVu Serif\", serif"
        );
        assert_eq!(
            fonts::SMALLCAPS,
            "\"Palatino Linotype\", Palatino, Georgia, \"Liberation Serif\", \"DejaVu Serif\", serif"
        );
        assert_eq!(fonts::MONO, "JetBrains Mono, monospace");
        assert_eq!(type_scale::BODY_SIZE, 15.0);
        assert_eq!(type_scale::BODY_LINE_HEIGHT, 1.4);
        assert_eq!(type_scale::ITEM_NAME_SIZE, 20.0);
        assert_eq!(type_scale::VERDICT_SIZE, 30.0);
        assert_eq!(type_scale::REGULAR_WEIGHT, 400);
        assert_eq!(type_scale::BOLD_WEIGHT, 700);
    }

    #[test]
    fn shape_stroke_layout_and_motion_tokens_match_design() {
        assert_eq!(layout::PANEL_WIDTH, 628.0);
        assert_eq!(layout::PANEL_HEIGHT, 640.0);
        assert_eq!(layout::RAIL_WIDTH, 108.0);
        assert_eq!(layout::RADIUS, 0.0);
        assert_eq!(layout::HAIRLINE, 1.0);
        assert_eq!(layout::BRACKET_SIZE, 14.0);
        assert_eq!(layout::BRACKET_INSET, 3.0);
        assert_eq!(motion::PULSE_PERIOD_SECS, 1.2);
        assert_eq!(motion::TRANSITION_FAST_MS, 150);
        assert_eq!(motion::BUSY_OPACITY, 0.45);
    }
}
