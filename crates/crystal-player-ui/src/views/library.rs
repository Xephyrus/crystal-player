//! Library page: local media rows plus background folder scanning actions.

use super::{ClickHandler, IdClickHandler};
use crate::theme::{
    FONT_BODY, FONT_BRAND, FONT_CAPTION, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, SPACE_4, SPACE_6,
    Theme, font_size, radius, space,
};
use crystal_player_application::{LibraryEntryView, PlaybackSnapshot};
use gpui::{AnyElement, FocusHandle, IntoElement, SharedString, div, prelude::*};

/// Renders the local media library and its scan / open actions.
#[allow(clippy::too_many_arguments)]
pub fn library_view(
    snapshot: &PlaybackSnapshot,
    url_draft: &str,
    url_focused: bool,
    url_focus_handle: &FocusHandle,
    on_scan_music: ClickHandler,
    on_scan_demo: ClickHandler,
    on_choose_folder: ClickHandler,
    on_open_files: ClickHandler,
    on_paste_url: ClickHandler,
    on_play_url: ClickHandler,
    on_focus_url: ClickHandler,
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
        .unwrap_or_else(|| {
            "Scan folders, open files, or paste an http(s) stream URL to build your library and queue."
                .into()
        })
        .into();
    let status_color = if scanning {
        theme.accent()
    } else {
        theme.text_muted()
    };
    let url_label: SharedString = if url_draft.is_empty() {
        "Stream URL · https://…".into()
    } else {
        url_draft.to_owned().into()
    };
    let url_color = if url_draft.is_empty() {
        theme.text_muted()
    } else {
        theme.text_primary()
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
                    .child("Use Scan, Choose Folder, or Open Files to import local audio."),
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
                            "library-open-files",
                            "Open Files",
                            true,
                            theme,
                            on_open_files,
                        ))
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
                .flex()
                .items_center()
                .gap(space(SPACE_2))
                .child(
                    div()
                        .id("library-url-field")
                        .track_focus(url_focus_handle)
                        .flex_1()
                        .px(space(SPACE_3))
                        .py(space(SPACE_2))
                        .rounded(radius(RADIUS_MD))
                        .bg(theme.bg_secondary())
                        .border_1()
                        .border_color(if url_focused {
                            theme.accent()
                        } else {
                            theme.border()
                        })
                        .text_size(font_size(FONT_CAPTION))
                        .text_color(url_color)
                        .cursor_pointer()
                        .child(url_label)
                        .on_click({
                            let on_focus_url = on_focus_url.clone();
                            move |event, window, cx| on_focus_url(event, window, cx)
                        }),
                )
                .child(scan_button(
                    "library-paste-url",
                    "Paste URL",
                    true,
                    theme,
                    on_paste_url,
                ))
                .child(scan_button(
                    "library-play-url",
                    "Play Stream",
                    !url_draft.trim().is_empty(),
                    theme,
                    on_play_url,
                )),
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
        .child(
            div()
                .id(play_id)
                .flex()
                .flex_1()
                .items_center()
                .justify_between()
                .px(space(SPACE_3))
                .py(space(SPACE_2))
                .rounded(radius(RADIUS_MD))
                .bg(theme.bg_secondary())
                .hover(|style| style.bg(theme.bg_tertiary()))
                .cursor_pointer()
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
                )
                .on_click({
                    let on_play = on_play.clone();
                    move |event, window, cx| on_play(id, event, window, cx)
                }),
        )
        .child(
            div()
                .id(favorite_id)
                .px(space(SPACE_2))
                .py(space(SPACE_2))
                .rounded(radius(RADIUS_MD))
                .bg(theme.bg_tertiary())
                .text_size(font_size(FONT_BODY))
                .text_color(star_color)
                .hover(|style| style.opacity(0.9))
                .cursor_pointer()
                .child(star)
                .on_click({
                    let on_toggle_favorite = on_toggle_favorite.clone();
                    move |event, window, cx| on_toggle_favorite(id, event, window, cx)
                }),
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
        .text_size(font_size(FONT_BODY))
        .text_color(theme.text_primary())
        .opacity(if enabled { 1.0 } else { 0.4 })
        .when(enabled, |this| {
            this.hover(|style| style.opacity(0.9))
                .cursor_pointer()
                .on_click(move |event, window, cx| on_click(event, window, cx))
        })
        .when(!enabled, |this| this.cursor_default())
        .child(label)
}
