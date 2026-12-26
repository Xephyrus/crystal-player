//! Settings page: language, appearance icons, and unified playback advance mode.

use super::{ClickHandler, SettingsCommandHandler};
use crate::components::common::TextTooltip;
use crate::components::icons::{ICON_SIZE, IconName, icon};
use crate::i18n;
use crate::theme::{
    FONT_BODY, FONT_BRAND, FONT_CAPTION, RADIUS_MD, SETTINGS_APPEARANCE_HIT, SETTINGS_CHOICE_MIN_W,
    SPACE_2, SPACE_3, SPACE_4, SPACE_6, Theme, font_size, radius, size_px, space,
};
use crystal_player_application::diagnostics::{AppDiagnostics, app_diagnostics};
use crystal_player_application::{
    AppSettings, PlaybackAdvanceMode, PlaybackCommand, UiAppearance, UiLocale,
};
use gpui::{IntoElement, SharedString, StatefulInteractiveElement, div, prelude::*};

/// Settings actions dispatched by the shell.
pub struct SettingsHandlers {
    pub on_command: SettingsCommandHandler,
    pub on_copy_diagnostics: ClickHandler,
    pub on_open_data_dir: ClickHandler,
}

/// Renders the Settings section for the current preferences.
pub fn settings_view(settings: &AppSettings, handlers: SettingsHandlers) -> impl IntoElement {
    let theme = Theme::current();
    let SettingsHandlers {
        on_command,
        on_copy_diagnostics,
        on_open_data_dir,
    } = handlers;

    div()
        .id("settings-scroll")
        .flex()
        .flex_col()
        .size_full()
        .overflow_y_scroll()
        .p(space(SPACE_6))
        .gap(space(SPACE_6))
        .child(
            div()
                .text_size(font_size(FONT_BRAND))
                .text_color(theme.text_primary())
                .child(i18n::PAGE_SETTINGS()),
        )
        .child(settings_card(
            i18n::SETTINGS_LANGUAGE(),
            None,
            theme,
            vec![
                text_choice(
                    i18n::SETTINGS_LOCALE_ZH(),
                    matches!(settings.locale, UiLocale::Zh),
                    PlaybackCommand::SetLocale(UiLocale::Zh),
                    on_command.clone(),
                    theme,
                ),
                text_choice(
                    i18n::SETTINGS_LOCALE_EN(),
                    matches!(settings.locale, UiLocale::En),
                    PlaybackCommand::SetLocale(UiLocale::En),
                    on_command.clone(),
                    theme,
                ),
            ],
        ))
        .child(settings_card(
            i18n::SETTINGS_APPEARANCE(),
            Some(i18n::SETTINGS_APPEARANCE_HINT()),
            theme,
            vec![
                appearance_icon(
                    "settings-appearance-light",
                    IconName::Sun,
                    i18n::TIP_APPEARANCE_LIGHT(),
                    matches!(settings.appearance, UiAppearance::Light),
                    PlaybackCommand::SetAppearance(UiAppearance::Light),
                    on_command.clone(),
                    theme,
                ),
                appearance_icon(
                    "settings-appearance-dark",
                    IconName::Moon,
                    i18n::TIP_APPEARANCE_DARK(),
                    matches!(settings.appearance, UiAppearance::Dark),
                    PlaybackCommand::SetAppearance(UiAppearance::Dark),
                    on_command.clone(),
                    theme,
                ),
                appearance_icon(
                    "settings-appearance-system",
                    IconName::Monitor,
                    i18n::TIP_APPEARANCE_SYSTEM(),
                    matches!(settings.appearance, UiAppearance::System),
                    PlaybackCommand::SetAppearance(UiAppearance::System),
                    on_command.clone(),
                    theme,
                ),
                appearance_icon(
                    "settings-appearance-default",
                    IconName::Sparkles,
                    i18n::TIP_APPEARANCE_DEFAULT(),
                    matches!(settings.appearance, UiAppearance::Default),
                    PlaybackCommand::SetAppearance(UiAppearance::Default),
                    on_command.clone(),
                    theme,
                ),
            ],
        ))
        .child(settings_card(
            i18n::SETTINGS_PLAYBACK_MODE(),
            Some(i18n::SETTINGS_PLAYBACK_MODE_HINT()),
            theme,
            mode_choices(settings.advance_mode, on_command, theme),
        ))
        .child(diagnostics_card(
            &app_diagnostics(),
            theme,
            on_copy_diagnostics,
            on_open_data_dir,
        ))
}

fn diagnostics_card(
    diagnostics: &AppDiagnostics,
    theme: Theme,
    on_copy: ClickHandler,
    on_open: ClickHandler,
) -> impl IntoElement {
    settings_card(
        i18n::SETTINGS_DIAGNOSTICS(),
        Some(i18n::SETTINGS_DIAGNOSTICS_HINT()),
        theme,
        vec![
            info_line(
                i18n::SETTINGS_VERSION(),
                format!("{} {}", diagnostics.app_name, diagnostics.version).into(),
                theme,
            ),
            info_line(
                i18n::SETTINGS_DATA_DIR(),
                diagnostics.data_dir.display().to_string().into(),
                theme,
            ),
            info_line(
                i18n::SETTINGS_DATABASE(),
                diagnostics.database_path.display().to_string().into(),
                theme,
            ),
            div()
                .flex()
                .flex_wrap()
                .gap(space(SPACE_2))
                .child(settings_button(
                    "settings-copy-diagnostics",
                    i18n::BTN_COPY_DIAGNOSTICS(),
                    theme,
                    on_copy,
                ))
                .child(settings_button(
                    "settings-open-data-dir",
                    i18n::BTN_OPEN_DATA_DIR(),
                    theme,
                    on_open,
                ))
                .into_any_element(),
        ],
    )
}

fn info_line(label: &'static str, value: SharedString, theme: Theme) -> gpui::AnyElement {
    div()
        .flex()
        .flex_wrap()
        .gap(space(SPACE_2))
        .child(
            div()
                .flex_none()
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_muted())
                .child(label),
        )
        .child(
            div()
                .min_w(size_px(0.0))
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_primary())
                .child(value),
        )
        .into_any_element()
}

fn settings_button(
    id: &'static str,
    label: &'static str,
    theme: Theme,
    on_click: ClickHandler,
) -> impl IntoElement {
    div()
        .id(id)
        .px(space(SPACE_3))
        .py(space(SPACE_2))
        .rounded(radius(RADIUS_MD))
        .bg(theme.bg_tertiary())
        .border_1()
        .border_color(theme.bg_tertiary())
        .focusable()
        .tab_stop(true)
        .focus_visible(|style| style.border_1().border_color(theme.accent()))
        .text_size(font_size(FONT_CAPTION))
        .text_color(theme.text_primary())
        .cursor_pointer()
        .hover(|style| style.opacity(0.9))
        .active(|style| style.opacity(0.75))
        .on_click(move |event, window, cx| on_click(event, window, cx))
        .child(label)
}

fn mode_choices(
    selected: PlaybackAdvanceMode,
    on_command: SettingsCommandHandler,
    theme: Theme,
) -> Vec<gpui::AnyElement> {
    let modes = [
        (PlaybackAdvanceMode::Auto, i18n::SETTINGS_MODE_AUTO()),
        (PlaybackAdvanceMode::Manual, i18n::SETTINGS_MODE_MANUAL()),
        (PlaybackAdvanceMode::Shuffle, i18n::SETTINGS_MODE_SHUFFLE()),
        (PlaybackAdvanceMode::Loop, i18n::SETTINGS_MODE_LOOP()),
    ];
    modes
        .into_iter()
        .map(|(mode, label)| {
            text_choice(
                label,
                selected == mode,
                PlaybackCommand::SetAdvanceMode(mode),
                on_command.clone(),
                theme,
            )
        })
        .collect()
}

fn settings_card(
    title: impl Into<SharedString>,
    hint: Option<&'static str>,
    theme: Theme,
    choices: Vec<gpui::AnyElement>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(space(SPACE_3))
        .px(space(SPACE_4))
        .py(space(SPACE_4))
        .rounded(radius(RADIUS_MD))
        .bg(theme.bg_card())
        .border_1()
        .border_color(theme.border())
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space(SPACE_2))
                .child(
                    div()
                        .text_size(font_size(FONT_BODY))
                        .text_color(theme.text_primary())
                        .child(title.into()),
                )
                .when_some(hint, |this, hint| {
                    this.child(
                        div()
                            .text_size(font_size(FONT_CAPTION))
                            .text_color(theme.text_muted())
                            .child(hint),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(space(SPACE_2))
                .children(choices),
        )
}

fn text_choice(
    label: impl Into<SharedString>,
    selected: bool,
    command: PlaybackCommand,
    on_command: SettingsCommandHandler,
    theme: Theme,
) -> gpui::AnyElement {
    let label = label.into();
    let background = if selected {
        theme.accent()
    } else {
        theme.bg_tertiary()
    };
    div()
        .id(SharedString::from(format!("settings-choice-{label}")))
        .flex()
        .items_center()
        .justify_center()
        .px(space(SPACE_4))
        .py(space(SPACE_2))
        .rounded(radius(RADIUS_MD))
        .bg(background)
        .border_1()
        .border_color(background)
        .focusable()
        .tab_stop(true)
        .focus_visible(|style| style.border_1().border_color(theme.accent()))
        .text_size(font_size(FONT_CAPTION))
        .text_color(if selected {
            theme.on_accent()
        } else {
            theme.text_primary()
        })
        .min_w(size_px(SETTINGS_CHOICE_MIN_W))
        .text_center()
        .cursor_pointer()
        .hover(|style| style.opacity(0.9))
        .active(|style| style.opacity(0.75))
        .on_click(move |event, window, app| on_command(command.clone(), event, window, app))
        .child(label)
        .into_any_element()
}

fn appearance_icon(
    id: &'static str,
    name: IconName,
    tooltip: impl Into<SharedString>,
    selected: bool,
    command: PlaybackCommand,
    on_command: SettingsCommandHandler,
    theme: Theme,
) -> gpui::AnyElement {
    let tooltip = tooltip.into();
    let background = if selected {
        theme.accent()
    } else {
        theme.bg_tertiary()
    };
    let icon_color = if selected {
        theme.on_accent()
    } else {
        theme.text_primary()
    };
    div()
        .id(id)
        .aria_label(tooltip.clone())
        .flex()
        .items_center()
        .justify_center()
        .w(size_px(SETTINGS_APPEARANCE_HIT))
        .h(size_px(SETTINGS_APPEARANCE_HIT))
        .rounded(radius(RADIUS_MD))
        .bg(background)
        .border_1()
        .border_color(background)
        .focusable()
        .tab_stop(true)
        .focus_visible(|style| style.border_1().border_color(theme.accent()))
        .tooltip(move |_, cx| TextTooltip::view(tooltip.clone(), cx))
        .cursor_pointer()
        .hover(|style| style.opacity(0.9))
        .active(|style| style.opacity(0.75))
        .on_click(move |event, window, app| on_command(command.clone(), event, window, app))
        .child(icon(name, icon_color, ICON_SIZE))
        .into_any_element()
}
