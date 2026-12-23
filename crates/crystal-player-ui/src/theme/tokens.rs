//! Aggregated theme access helpers.

use super::{
    ACCENT, BG_CARD, BG_PRIMARY, BG_SECONDARY, BG_TERTIARY, BORDER, ERROR, SUCCESS, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY, token_rgb,
};
use gpui::Rgba;

/// Convenience accessors for the default dark theme.
#[derive(Debug, Clone, Copy, Default)]
pub struct Theme;

impl Theme {
    pub fn bg_primary(self) -> Rgba {
        token_rgb(BG_PRIMARY)
    }

    pub fn bg_secondary(self) -> Rgba {
        token_rgb(BG_SECONDARY)
    }

    pub fn bg_tertiary(self) -> Rgba {
        token_rgb(BG_TERTIARY)
    }

    pub fn bg_card(self) -> Rgba {
        token_rgb(BG_CARD)
    }

    pub fn text_primary(self) -> Rgba {
        token_rgb(TEXT_PRIMARY)
    }

    pub fn text_secondary(self) -> Rgba {
        token_rgb(TEXT_SECONDARY)
    }

    pub fn text_muted(self) -> Rgba {
        token_rgb(TEXT_MUTED)
    }

    pub fn accent(self) -> Rgba {
        token_rgb(ACCENT)
    }

    pub fn border(self) -> Rgba {
        token_rgb(BORDER)
    }

    pub fn success(self) -> Rgba {
        token_rgb(SUCCESS)
    }

    pub fn error(self) -> Rgba {
        token_rgb(ERROR)
    }
}
