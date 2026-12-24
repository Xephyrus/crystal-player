//! Library page: local media rows plus background folder scanning actions.

use super::{ClickHandler, IdClickHandler};
use crate::components::common::{TextTooltip, ThumbSpec, icon_button, loading_inline, media_thumb};
use crate::components::icons::{ICON_SIZE, IconName, icon};
use crate::i18n;
use crate::theme::{
    FONT_BODY, FONT_BRAND, FONT_CAPTION, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, SPACE_4, SPACE_6,
    Theme, font_size, radius, size_px, space,
};
use crystal_player_application::{LibraryEntryView, PlaybackSnapshot};
use gpui::{AnyElement, IntoElement, SharedString, StatefulInteractiveElement, div, prelude::*};

/// Page actions supplied by the shell to the Library view.
pub struct LibraryViewHandlers {
    /// Current Open URL draft text (static preview, paste-only).
    pub url_draft: String,
    /// Scan the Music folder.
    pub on_scan_music: ClickHandler,
    /// Scan the demo folder.
    pub on_scan_demo: ClickHandler,
    /// Choose and scan an arbitrary folder.
    pub on_choose_folder: ClickHandler,
    /// Open the multi-file picker.
    pub on_open_files: ClickHandler,
    /// Paste clipboard text into the URL draft.
    pub on_paste_url: ClickHandler,
    /// Play the current URL draft.
    pub on_play_url: ClickHandler,
    /// Play a library row by id.
    pub on_play_library: IdClickHandler,
    /// Toggle a favorite by library row id.
    pub on_toggle_favorite: IdClickHandler,
    /// Append a library row to its queue lane.
    pub on_add_library_to_queue: IdClickHandler,
    /// Promote a library row to play next in its queue lane.
    pub on_play_next_library: IdClickHandler,
}

/// Renders the local media library and its scan / open actions.
pub fn library_view(
    snapshot: &PlaybackSnapshot,
    handlers: LibraryViewHandlers,
) -> impl IntoElement {
    let LibraryViewHandlers {
        url_draft,
        on_scan_music,
        on_scan_demo,
        on_choose_folder,
        on_open_files,
        on_paste_url,
        on_play_url,
        on_play_library,
        on_toggle_favorite,
        on_add_library_to_queue,
        on_play_next_library,
    } = handlers;
    let theme = Theme::current();
    let count = snapshot.library.len();
    let heading: SharedString = format!("{} ({count})", i18n::PAGE_LIBRARY()).into();
    let scanning = snapshot.is_scanning;
    let status: SharedString = snapshot
        .library_message
        .clone()
        .unwrap_or_else(|| i18n::LIBRARY_DEFAULT_HINT().into())
        .into();
    let status_color = if scanning {
        theme.accent()
    } else {
        theme.text_muted()
    };
    let url_label: SharedString = if url_draft.is_empty() {
        i18n::LIBRARY_URL_EMPTY().into()
    } else {
        url_draft.clone().into()
    };
    let url_color = if url_draft.is_empty() {
        theme.text_muted()
    } else {
        theme.text_primary()
    };

    let rows: Vec<AnyElement> = snapshot
        .library
        .iter()
        .map(|entry| {
            library_row(
                entry,
                on_play_library.clone(),
                on_toggle_favorite.clone(),
                on_add_library_to_queue.clone(),
                on_play_next_library.clone(),
            )
        })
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
                    .child(i18n::LIBRARY_EMPTY_TITLE()),
            )
            .child(
                div()
                    .text_size(font_size(FONT_CAPTION))
                    .text_color(theme.text_muted())
                    .child(i18n::LIBRARY_EMPTY_BODY()),
            )
            .into_any_element()
    } else {
        div()
            .id("library-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(size_px(0.0))
            .gap(space(SPACE_1))
            .overflow_y_scroll()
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
                            i18n::BTN_OPEN_FILES(),
                            true,
                            theme,
                            on_open_files,
                        ))
                        .child(scan_button(
                            "library-scan-music",
                            i18n::BTN_SCAN_MUSIC(),
                            !scanning,
                            theme,
                            on_scan_music,
                        ))
                        .child(scan_button(
                            "library-scan-demo",
                            i18n::BTN_SCAN_DEMO(),
                            !scanning,
                            theme,
                            on_scan_demo,
                        ))
                        .child(scan_button(
                            "library-choose-folder",
                            i18n::BTN_CHOOSE_FOLDER(),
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
                        .id("library-url-preview")
                        .flex_1()
                        .px(space(SPACE_3))
                        .py(space(SPACE_2))
                        .rounded(radius(RADIUS_MD))
                        .bg(theme.bg_secondary())
                        .border_1()
                        .border_color(theme.border())
                        .text_size(font_size(FONT_CAPTION))
                        .text_color(url_color)
                        .child(url_label),
                )
                .child(scan_button(
                    "library-paste-url",
                    i18n::BTN_PASTE_URL(),
                    true,
                    theme,
                    on_paste_url,
                ))
                .child(scan_button(
                    "library-play-url",
                    i18n::BTN_PLAY_STREAM(),
                    !url_draft.trim().is_empty(),
                    theme,
                    on_play_url,
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(space(SPACE_2))
                .child(
                    div()
                        .text_size(font_size(FONT_CAPTION))
                        .text_color(status_color)
                        .child(status),
                )
                .when(scanning, |row| {
                    row.child(loading_inline(theme, ICON_SIZE - 2.0))
                }),
        )
        .child(body)
}

/// One library/catalog row: a clickable play area plus a sibling star button
/// (siblings rather than nested click targets so both actions stay independent).
pub(super) fn library_row(
    entry: &LibraryEntryView,
    on_play: IdClickHandler,
    on_toggle_favorite: IdClickHandler,
    on_add_to_queue: IdClickHandler,
    on_play_next: IdClickHandler,
) -> AnyElement {
    let theme = Theme::current();
    let id = entry.id;
    let title: SharedString = entry.title.clone().into();
    // Artist/album when tagged; otherwise a localized kind line (never English
    // hard-coded in the application layer).
    let subtitle: SharedString = if !entry.subtitle.trim().is_empty() {
        entry.subtitle.clone().into()
    } else if entry.is_video {
        i18n::LIBRARY_KIND_VIDEO().into()
    } else {
        i18n::LIBRARY_KIND_AUDIO().into()
    };
    let kind_badge: SharedString = if entry.is_video {
        i18n::BADGE_VIDEO().into()
    } else {
        i18n::BADGE_AUDIO().into()
    };
    let duration: SharedString = entry.duration_label.clone().into();
    let is_favorite = entry.is_favorite;
    let is_video = entry.is_video;
    let play_id = SharedString::from(format!("library-play-{id}"));
    let favorite_id = SharedString::from(format!("library-favorite-{id}"));
    let queue_id = SharedString::from(format!("library-queue-{id}"));
    let play_next_id = SharedString::from(format!("library-play-next-{id}"));
    let star_group = SharedString::from(format!("favorite-star-{id}"));
    // Idle: outline / filled. Hover previews the opposite Lucide glyph
    // (StarFilled to add, StarOff to remove) — never text stand-ins.
    let idle_icon = if is_favorite {
        IconName::StarFilled
    } else {
        IconName::Star
    };
    let hover_icon = if is_favorite {
        IconName::StarOff
    } else {
        IconName::StarFilled
    };
    let idle_color = if is_favorite {
        theme.accent()
    } else {
        theme.text_muted()
    };
    let hover_color = if is_favorite {
        theme.text_muted()
    } else {
        theme.text_primary()
    };
    let star_tip: SharedString = if is_favorite {
        i18n::TIP_UNFAVORITE().into()
    } else {
        i18n::TIP_FAVORITE().into()
    };

    let thumb_el = media_thumb(
        ThumbSpec {
            thumbnail: entry.thumbnail.as_deref(),
            size: 56.0,
            is_video,
            border: theme.border(),
            ..Default::default()
        },
        theme,
    );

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
                .gap(space(SPACE_3))
                .px(space(SPACE_3))
                .py(space(SPACE_2))
                .rounded(radius(RADIUS_MD))
                .bg(theme.bg_secondary())
                .hover(|style| style.bg(theme.bg_tertiary()))
                .cursor_pointer()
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
                                        .text_color(if is_video {
                                            theme.accent()
                                        } else {
                                            theme.text_secondary()
                                        })
                                        .child(kind_badge),
                                ),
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
                .group(star_group.clone())
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .w(space(SPACE_6))
                .h(space(SPACE_6))
                .rounded(radius(RADIUS_MD))
                .bg(theme.bg_tertiary())
                .tooltip(move |_, cx| TextTooltip::view(star_tip.clone(), cx))
                .hover(|style| {
                    if is_favorite {
                        style.bg(theme.bg_secondary())
                    } else {
                        style.bg(theme.accent())
                    }
                })
                .active(|style| style.opacity(0.75))
                .cursor_pointer()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .group_hover(star_group.clone(), |style| style.invisible())
                        .child(icon(idle_icon, idle_color, ICON_SIZE)),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .invisible()
                        .group_hover(star_group, |style| style.visible())
                        .child(icon(hover_icon, hover_color, ICON_SIZE)),
                )
                .on_click({
                    let on_toggle_favorite = on_toggle_favorite.clone();
                    move |event, window, cx| on_toggle_favorite(id, event, window, cx)
                }),
        )
        .child(icon_button(
            queue_id,
            IconName::ListPlus,
            i18n::TIP_ADD_TO_QUEUE(),
            theme.bg_tertiary(),
            true,
            move |event, window, cx| on_add_to_queue(id, event, window, cx),
        ))
        .child(icon_button(
            play_next_id,
            IconName::SkipForward,
            i18n::TIP_PLAY_NEXT(),
            theme.bg_tertiary(),
            true,
            move |event, window, cx| on_play_next(id, event, window, cx),
        ))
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
                .active(|style| style.opacity(0.75))
                .cursor_pointer()
                .on_click(move |event, window, cx| on_click(event, window, cx))
        })
        .when(!enabled, |this| this.cursor_default())
        .child(label)
}
