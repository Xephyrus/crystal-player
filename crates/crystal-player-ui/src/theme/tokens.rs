//! Aggregated theme access helpers.

use super::{
    ACCENT, BG_CARD, BG_PRIMARY, BG_SECONDARY, BG_TERTIARY, BORDER, ERROR, HIT_TEST_FILL_RGBA,
    LIGHT_ACCENT, LIGHT_BG_CARD, LIGHT_BG_PRIMARY, LIGHT_BG_SECONDARY, LIGHT_BG_TERTIARY,
    LIGHT_BORDER, LIGHT_TEXT_MUTED, LIGHT_TEXT_PRIMARY, LIGHT_TEXT_SECONDARY, SUCCESS, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY, TRANSPARENT_RGBA, VIDEO_LETTERBOX, WINDOW_CLOSE,
    WINDOW_CLOSE_HOVER, token_rgb, token_rgba,
};
use crystal_player_application::UiAppearance;
use gpui::Rgba;
use std::cell::Cell;

thread_local! {
    static APPEARANCE: Cell<UiAppearance> = const { Cell::new(UiAppearance::Dark) };
}

/// Theme accessors that honor the selected appearance.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    appearance: UiAppearance,
}

impl Default for Theme {
    fn default() -> Self {
        Self::current()
    }
}

impl Theme {
    /// Builds a theme for the given appearance.
    pub fn new(appearance: UiAppearance) -> Self {
        Self { appearance }
    }

    /// Installs the active appearance for [`Theme::current`] lookups.
    pub fn install(appearance: UiAppearance) {
        APPEARANCE.set(appearance);
    }

    /// Returns the theme for the appearance installed on this UI thread.
    pub fn current() -> Self {
        Self::new(APPEARANCE.get())
    }

    pub fn appearance(self) -> UiAppearance {
        self.appearance
    }

    /// Whether the explicit light palette is active.
    pub fn is_light(self) -> bool {
        matches!(self.appearance, UiAppearance::Light)
    }

    pub fn bg_primary(self) -> Rgba {
        token_rgb(if self.is_light() {
            LIGHT_BG_PRIMARY
        } else {
            BG_PRIMARY
        })
    }

    pub fn bg_secondary(self) -> Rgba {
        token_rgb(if self.is_light() {
            LIGHT_BG_SECONDARY
        } else {
            BG_SECONDARY
        })
    }

    pub fn bg_tertiary(self) -> Rgba {
        token_rgb(if self.is_light() {
            LIGHT_BG_TERTIARY
        } else {
            BG_TERTIARY
        })
    }

    pub fn bg_card(self) -> Rgba {
        token_rgb(if self.is_light() {
            LIGHT_BG_CARD
        } else {
            BG_CARD
        })
    }

    pub fn text_primary(self) -> Rgba {
        token_rgb(if self.is_light() {
            LIGHT_TEXT_PRIMARY
        } else {
            TEXT_PRIMARY
        })
    }

    pub fn text_secondary(self) -> Rgba {
        token_rgb(if self.is_light() {
            LIGHT_TEXT_SECONDARY
        } else {
            TEXT_SECONDARY
        })
    }

    pub fn text_muted(self) -> Rgba {
        token_rgb(if self.is_light() {
            LIGHT_TEXT_MUTED
        } else {
            TEXT_MUTED
        })
    }

    pub fn accent(self) -> Rgba {
        token_rgb(if self.is_light() {
            LIGHT_ACCENT
        } else {
            ACCENT
        })
    }

    /// Foreground for solid accent backgrounds (primary buttons / selected
    /// chips). White works with both the dark and the darker light accent.
    pub fn on_accent(self) -> Rgba {
        token_rgb(0xFFFFFF)
    }

    pub fn border(self) -> Rgba {
        token_rgb(if self.is_light() {
            LIGHT_BORDER
        } else {
            BORDER
        })
    }

    pub fn success(self) -> Rgba {
        token_rgb(SUCCESS)
    }

    pub fn error(self) -> Rgba {
        token_rgb(ERROR)
    }

    /// Classic Windows caption close red (idle).
    pub fn window_close(self) -> Rgba {
        token_rgb(WINDOW_CLOSE)
    }

    /// Darker close red used on hover.
    pub fn window_close_hover(self) -> Rgba {
        token_rgb(WINDOW_CLOSE_HOVER)
    }

    /// Black letterbox behind video (independent of light/dark chrome).
    pub fn video_letterbox(self) -> Rgba {
        token_rgb(VIDEO_LETTERBOX)
    }

    /// Fully transparent fill / border for invisible hit targets.
    pub fn transparent(self) -> Rgba {
        token_rgba(TRANSPARENT_RGBA)
    }

    /// Near-invisible fill so GPUI hit-tests over an HWND video plate.
    pub fn hit_test_fill(self) -> Rgba {
        token_rgba(HIT_TEST_FILL_RGBA)
    }
}
