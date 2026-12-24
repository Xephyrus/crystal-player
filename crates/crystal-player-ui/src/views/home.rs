//! Home page: shortcuts, recent history, and a light status summary.

use super::{ClickHandler, IdClickHandler};
use crate::components::common::{ThumbSpec, media_thumb};
use crate::i18n;
use crate::theme::{
    FONT_BODY, FONT_BRAND, FONT_CAPTION, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, SPACE_4, SPACE_6,
    Theme, font_size, radius, size_px, space,
};
use crystal_player_application::PlaybackSnapshot;
use gpui::{IntoElement, SharedString, div, prelude::*};

const HOME_RECENT_LIMIT: usize = 8;

/// Actions wired by the shell into the Home page.
pub struct HomeHandlers {
    pub on_open_files: ClickHandler,
    pub on_load_demo: ClickHandler,
    pub on_go_player: ClickHandler,
    pub on_go_library: ClickHandler,
    pub on_go_history: ClickHandler,
    pub on_play_history: IdClickHandler,
}

/// Renders a functional Home landing page.
pub fn home_view(snapshot: &PlaybackSnapshot, handlers: HomeHandlers) -> impl IntoElement {
    let theme = Theme::current();
    let now_playing: SharedString = if snapshot.current_media.is_some() {
        snapshot.title().into()
    } else {
        i18n::NO_MEDIA().into()
    };
    let state_label: SharedString = i18n::snapshot_state_label(snapshot).into();
    let library_count = snapshot.library.len();
    let favorite_count = snapshot.library.iter().filter(|e| e.is_favorite).count();
    let history_count = snapshot.history.len();
    let summary: SharedString = format!(
        "{}: {library_count} · {}: {favorite_count} · {}: {history_count}",
        i18n::NAV_LIBRARY(),
        i18n::NAV_FAVORITES(),
        i18n::NAV_HISTORY(),
    )
    .into();

    let recent: Vec<_> = snapshot.history.iter().take(HOME_RECENT_LIMIT).collect();

    div()
        .flex()
        .flex_col()
        .size_full()
        .p(space(SPACE_6))
        .gap(space(SPACE_6))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space(SPACE_2))
                .child(
                    div()
                        .text_size(font_size(FONT_BRAND))
                        .text_color(theme.text_primary())
                        .child(i18n::PAGE_HOME()),
                )
                .child(
                    div()
                        .text_size(font_size(FONT_CAPTION))
                        .text_color(theme.text_muted())
                        .child(summary),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space(SPACE_2))
                .child(section_title(i18n::HOME_NOW_PLAYING(), theme))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(space(SPACE_3))
                        .py(space(SPACE_3))
                        .rounded(radius(RADIUS_MD))
                        .bg(theme.bg_card())
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(space(SPACE_1))
                                .min_w(size_px(0.0))
                                .child(
                                    div()
                                        .text_size(font_size(FONT_BODY))
                                        .text_color(theme.text_primary())
                                        .child(now_playing),
                                )
                                .child(
                                    div()
                                        .text_size(font_size(FONT_CAPTION))
                                        .text_color(theme.text_muted())
                                        .child(state_label),
                                ),
                        )
                        .child(home_button(
                            "home-go-player",
                            i18n::HOME_OPEN_PLAYER(),
                            theme,
                            handlers.on_go_player,
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space(SPACE_2))
                .child(section_title(i18n::HOME_SHORTCUTS(), theme))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(space(SPACE_2))
                        .child(home_button(
                            "home-open-files",
                            i18n::BTN_OPEN_FILES(),
                            theme,
                            handlers.on_open_files,
                        ))
                        .child(home_button(
                            "home-load-demo",
                            i18n::BTN_LOAD_DEMO(),
                            theme,
                            handlers.on_load_demo,
                        ))
                        .child(home_button(
                            "home-go-library",
                            i18n::PAGE_LIBRARY(),
                            theme,
                            handlers.on_go_library,
                        ))
                        .child(home_button(
                            "home-go-history",
                            i18n::PAGE_HISTORY(),
                            theme,
                            handlers.on_go_history,
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space(SPACE_2))
                .flex_1()
                .min_h(size_px(0.0))
                .child(section_title(i18n::HOME_RECENT(), theme))
                .child(if recent.is_empty() {
                    div()
                        .px(space(SPACE_3))
                        .py(space(SPACE_4))
                        .rounded(radius(RADIUS_MD))
                        .bg(theme.bg_card())
                        .text_size(font_size(FONT_CAPTION))
                        .text_color(theme.text_muted())
                        .child(i18n::HISTORY_EMPTY_BODY())
                        .into_any_element()
                } else {
                    let on_play = handlers.on_play_history;
                    let rows = recent.into_iter().map(|entry| {
                        let id = entry.id;
                        let title: SharedString = entry.title.clone().into();
                        let progress: SharedString = entry.progress_label.clone().into();
                        let on_play = on_play.clone();
                        let is_video = entry.is_video;
                        let is_stream = entry.is_stream;
                        let kind: SharedString = if is_stream {
                            i18n::BADGE_STREAM().into()
                        } else if is_video {
                            i18n::BADGE_VIDEO().into()
                        } else {
                            i18n::BADGE_AUDIO().into()
                        };
                        let thumb_el = media_thumb(
                            ThumbSpec {
                                thumbnail: entry.thumbnail.as_deref(),
                                size: 40.0,
                                is_video,
                                is_stream,
                                border: theme.border(),
                                ..Default::default()
                            },
                            theme,
                        );
                        div()
                            .id(SharedString::from(format!("home-history-{id}")))
                            .flex()
                            .items_center()
                            .gap(space(SPACE_3))
                            .px(space(SPACE_3))
                            .py(space(SPACE_2))
                            .rounded(radius(RADIUS_MD))
                            .bg(theme.bg_secondary())
                            .hover(|style| style.bg(theme.bg_tertiary()))
                            .cursor_pointer()
                            .on_click(move |event, window, cx| on_play(id, event, window, cx))
                            .child(thumb_el)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w(size_px(0.0))
                                    .gap(space(SPACE_1))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(space(SPACE_2))
                                            .min_w(size_px(0.0))
                                            .child(
                                                div()
                                                    .text_size(font_size(FONT_BODY))
                                                    .text_color(theme.text_primary())
                                                    .whitespace_nowrap()
                                                    .overflow_hidden()
                                                    .text_ellipsis()
                                                    .child(title),
                                            )
                                            .child(
                                                div()
                                                    .flex_none()
                                                    .px(space(SPACE_2))
                                                    .py(space(SPACE_1))
                                                    .rounded(radius(RADIUS_MD))
                                                    .bg(theme.bg_tertiary())
                                                    .text_size(font_size(FONT_CAPTION))
                                                    .text_color(if is_video || is_stream {
                                                        theme.accent()
                                                    } else {
                                                        theme.text_secondary()
                                                    })
                                                    .child(kind),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(font_size(FONT_CAPTION))
                                    .text_color(theme.text_muted())
                                    .child(progress),
                            )
                    });
                    div()
                        .id("home-recent-scroll")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h(size_px(0.0))
                        .gap(space(SPACE_2))
                        .overflow_y_scroll()
                        .children(rows)
                        .into_any_element()
                }),
        )
}

fn section_title(title: impl Into<SharedString>, theme: Theme) -> impl IntoElement {
    div()
        .text_size(font_size(FONT_BODY))
        .text_color(theme.text_secondary())
        .child(title.into())
}

fn home_button(
    id: &'static str,
    label: impl Into<SharedString>,
    theme: Theme,
    on_click: ClickHandler,
) -> impl IntoElement {
    let label = label.into();
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .px(space(SPACE_4))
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
        .text_center()
        .cursor_pointer()
        .hover(|style| style.opacity(0.9))
        .active(|style| style.opacity(0.75))
        .on_click(move |event, window, cx| on_click(event, window, cx))
        .child(label)
}
