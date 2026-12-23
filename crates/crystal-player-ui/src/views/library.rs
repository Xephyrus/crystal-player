//! Library page: local media rows plus background folder scanning actions.

use super::{ClickHandler, IdClickHandler};
use crate::theme::{
    FONT_BODY, FONT_BRAND, FONT_CAPTION, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, SPACE_4, SPACE_6,
    Theme, font_size, radius, space,
};
use crystal_player_application::{LibraryEntryView, PlaybackSnapshot};
use gpui::{AnyElement, App, ClickEvent, IntoElement, SharedString, Window, div, prelude::*};

/// Renders the local media library and its scan actions.
pub fn library_view(
    snapshot: &PlaybackSnapshot,
    on_scan_music: ClickHandler,
    on_scan_demo: ClickHandler,
    on_choose_folder: ClickHandler,
    on_play_library: IdClickHandler,
    on_toggle_favorite: IdClickHandler,
) -> impl IntoElement {
    let theme = Theme;
    let count = snapshot.library.len();
    let heading: SharedString = format!("Library ({count})").into();
    let scanning = snapshot.is_scanning;
    let status: SharedString = snapshot
        .library_message
        .clone()
        .unwrap_or_else(|| "Scan Music, Demo, or choose any folder to build the library.".into())
        .into();
    let status_color = if scanning {
        theme.accent()
    } else {
        theme.text_muted()
    };

    let rows: Vec<AnyElement> = snapshot
        .library
        .iter()
        .map(|entry| library_row(entry, on_play_library.clone(), on_toggle_favorite.clone()))
        .collect();

    let body = if count == 0 {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(space(SPACE_2))
            .child(
                div()
                    .text_size(font_size(FONT_BRAND))
                    .text_color(theme.text_primary())
                    .child("No library items yet"),
            )
            .child(
                div()
                    .text_size(font_size(FONT_CAPTION))
                    .text_color(theme.text_muted())
                    .child(
                        "Use Scan Music Folder, Scan Demo, or Choose Folder to import local audio.",
                    ),
            )
            .into_any_element()
    } else {
        div()
            .flex()
            .flex_col()
            .gap(space(SPACE_1))
            .children(rows)
            .into_any_element()
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .p(space(SPACE_6))
        .gap(space(SPACE_4))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(font_size(FONT_BRAND))
                        .text_color(theme.text_primary())
                        .child(heading),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(space(SPACE_2))
                        .child(scan_button(
                            "library-scan-music",
                            "Scan Music Folder",
                            !scanning,
                            theme,
                            on_scan_music,
                        ))
                        .child(scan_button(
                            "library-scan-demo",
                            "Scan Demo",
                            !scanning,
                            theme,
                            on_scan_demo,
                        ))
                        .child(scan_button(
                            "library-choose-folder",
                            "Choose Folder",
                            !scanning,
                            theme,
                            on_choose_folder,
                        )),
                ),
        )
        .child(
            div()
                .text_size(font_size(FONT_CAPTION))
                .text_color(status_color)
                .child(status),
        )
        .child(body)
}

/// One library/catalog row: a clickable play area plus a sibling star button
/// (siblings rather than nested click targets so both actions stay independent).
pub(super) fn library_row(
    entry: &LibraryEntryView,
    on_play: IdClickHandler,
    on_toggle_favorite: IdClickHandler,
) -> AnyElement {
    let theme = Theme;
    let id = entry.id;
    let title: SharedString = entry.title.clone().into();
    let subtitle: SharedString = entry.subtitle.clone().into();
    let duration: SharedString = entry.duration_label.clone().into();
    let is_favorite = entry.is_favorite;
    let play_id = SharedString::from(format!("library-play-{id}"));
    let favorite_id = SharedString::from(format!("library-favorite-{id}"));
    let star: SharedString = if is_favorite {
        "★".into()
    } else {
        "☆".into()
    };
    let star_color = if is_favorite {
        theme.accent()
    } else {
        theme.text_muted()
    };

    div()
        .flex()
        .items_center()
        .gap(space(SPACE_2))
        .w_full()
        .px(space(SPACE_3))
        .py(space(SPACE_2))
        .rounded(radius(RADIUS_MD))
        .bg(theme.bg_card())
        .child(
            div()
                .id(play_id)
                .flex()
                .flex_1()
                .items_center()
                .justify_between()
                .gap(space(SPACE_3))
                .cursor_pointer()
                .hover(|style| style.opacity(0.92))
                .on_click(
                    move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                        on_play(id, event, window, cx)
                    },
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space(SPACE_1))
                        .child(
                            div()
                                .text_size(font_size(FONT_BODY))
                                .text_color(theme.text_primary())
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(font_size(FONT_CAPTION))
                                .text_color(theme.text_muted())
                                .child(subtitle),
                        ),
                )
                .child(
                    div()
                        .text_size(font_size(FONT_CAPTION))
                        .text_color(theme.text_muted())
                        .child(duration),
                ),
        )
        .child(
            div()
                .id(favorite_id)
                .flex()
                .items_center()
                .justify_center()
                .px(space(SPACE_2))
                .py(space(SPACE_1))
                .rounded(radius(RADIUS_MD))
                .bg(theme.bg_tertiary())
                .text_size(font_size(FONT_BODY))
                .text_color(star_color)
                .cursor_pointer()
                .hover(|style| style.opacity(0.9))
                .on_click(
                    move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                        on_toggle_favorite(id, event, window, cx)
                    },
                )
                .child(star),
        )
        .into_any_element()
}

fn scan_button(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    theme: Theme,
    on_click: ClickHandler,
) -> impl IntoElement {
    div()
        .id(id)
        .px(space(SPACE_3))
        .py(space(SPACE_2))
        .rounded(radius(RADIUS_MD))
        .bg(theme.bg_tertiary())
        .text_size(font_size(FONT_CAPTION))
        .text_color(theme.text_primary())
        .opacity(if enabled { 1.0 } else { 0.45 })
        .when(enabled, move |this| {
            this.hover(|style| style.opacity(0.9))
                .cursor_pointer()
                .on_click(
                    move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                        on_click(event, window, cx)
                    },
                )
        })
        .when(!enabled, |this| this.cursor_default())
        .child(label)
}
