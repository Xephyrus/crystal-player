//! Library page: local media rows plus background folder scanning actions.

use super::{BoundsHandler, ClickHandler, IdClickHandler};
use crate::components::common::{
    TextTooltip, ThumbSpec, empty_state, icon_button, loading_inline, media_thumb,
};
use crate::components::icons::{ICON_SIZE, IconName, icon};
use crate::i18n;
use crate::theme::{
    CONTROL_HIT, CONTROL_ICON_SIZE, FONT_BODY, FONT_BRAND, FONT_CAPTION, ICON_MD, ICON_SM,
    LIBRARY_ROW_H, RADIUS_MD, SCAN_PROGRESS_W, SEARCH_CLEAR_HIT, SEARCH_FIELD_H, SPACE_1, SPACE_2,
    SPACE_3, SPACE_4, SPACE_6, TRACK_HEIGHT_SCAN, Theme, font_size, radius, size_px, space,
};
use crystal_player_application::{LibraryEntryView, PlaybackSnapshot, ScanPhaseView};
use gpui::{
    AnyElement, IntoElement, SharedString, StatefulInteractiveElement, canvas, div, prelude::*,
    uniform_list,
};

/// Library row filter, applied by the view on the immutable snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibraryFilter {
    /// Show all rows.
    #[default]
    All,
    /// Show only favorited rows.
    Favorites,
}

/// Library row ordering selected from the toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibrarySort {
    /// Keep the repository / cache order.
    #[default]
    Default,
    /// Case-insensitive title ascending.
    TitleAsc,
    /// Case-insensitive title descending.
    TitleDesc,
    /// Known duration short to long; unknown durations last.
    DurationAsc,
    /// Known duration long to short; unknown durations last.
    DurationDesc,
}

impl LibrarySort {
    /// Cycles through the toolbar sort modes in display order.
    pub fn next(self) -> Self {
        match self {
            Self::Default => Self::TitleAsc,
            Self::TitleAsc => Self::TitleDesc,
            Self::TitleDesc => Self::DurationAsc,
            Self::DurationAsc => Self::DurationDesc,
            Self::DurationDesc => Self::Default,
        }
    }

    /// Localized label shown on the sort button.
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => i18n::LIBRARY_SORT_DEFAULT(),
            Self::TitleAsc => i18n::LIBRARY_SORT_TITLE_ASC(),
            Self::TitleDesc => i18n::LIBRARY_SORT_TITLE_DESC(),
            Self::DurationAsc => i18n::LIBRARY_SORT_DURATION_ASC(),
            Self::DurationDesc => i18n::LIBRARY_SORT_DURATION_DESC(),
        }
    }
}

/// Page actions supplied by the shell to the Library view.
pub struct LibraryViewHandlers {
    /// Current Open URL draft text (static preview, paste-only).
    pub url_draft: String,
    /// IME-aware inline search input supplied by the shell.
    pub search_input: AnyElement,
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
    /// Reveal the local library file in the OS file manager.
    pub on_reveal_library: IdClickHandler,
    /// Remove a library row without deleting the file on disk.
    pub on_remove_library: IdClickHandler,
    /// Current search text (typed while search mode is active).
    pub query: String,
    /// Whether the search field currently captures keyboard input.
    pub search_active: bool,
    /// Active sort mode.
    pub sort: LibrarySort,
    /// Active favorite filter.
    pub filter: LibraryFilter,
    /// Enter search mode and focus the root.
    pub on_search: ClickHandler,
    /// Clear the search query and leave search mode.
    pub on_clear_search: ClickHandler,
    /// Report the search field layout bounds for outside-click blur.
    pub on_search_bounds: BoundsHandler,
    /// Cycle through sort modes.
    pub on_sort_cycle: ClickHandler,
    /// Show all rows.
    pub on_filter_all: ClickHandler,
    /// Show only favorite rows.
    pub on_filter_favorites: ClickHandler,
    /// Cooperatively cancel the active library scan.
    pub on_cancel_scan: ClickHandler,
}

/// Renders the local media library and its scan / open actions.
pub fn library_view(
    snapshot: &PlaybackSnapshot,
    handlers: LibraryViewHandlers,
) -> impl IntoElement {
    let LibraryViewHandlers {
        url_draft,
        search_input,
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
        on_reveal_library,
        on_remove_library,
        query,
        search_active,
        sort,
        filter,
        on_search,
        on_clear_search,
        on_search_bounds,
        on_sort_cycle,
        on_filter_all,
        on_filter_favorites,
        on_cancel_scan,
    } = handlers;
    let theme = Theme::current();
    let total_count = snapshot.library.len();
    let filters_active = !query.trim().is_empty() || filter != LibraryFilter::All;
    let mut visible = filter_library_entries(&snapshot.library, &query, filter);
    sort_library_entries(&mut visible, sort);
    let count = visible.len();
    let heading: SharedString = if filters_active {
        format!("{} ({count}/{total_count})", i18n::PAGE_LIBRARY()).into()
    } else {
        format!("{} ({total_count})", i18n::PAGE_LIBRARY()).into()
    };
    let scanning = snapshot.is_scanning;
    let scan_progress = snapshot.scan_progress.as_ref();
    let progress_label: Option<SharedString> = scan_progress.map(|progress| {
        match progress.phase {
            ScanPhaseView::Enumerating => i18n::scan_progress_enumerating(progress.candidates),
            ScanPhaseView::Probing => {
                i18n::scan_progress_probing(progress.processed, progress.candidates)
            }
        }
        .into()
    });
    let progress_ratio = scan_progress.and_then(|progress| {
        (progress.phase == ScanPhaseView::Probing && progress.candidates > 0)
            .then_some((progress.processed as f32 / progress.candidates as f32).clamp(0.0, 1.0))
    });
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

    let visible_entries: Vec<LibraryEntryView> = visible.into_iter().cloned().collect();

    let body = if total_count == 0 {
        empty_state(i18n::LIBRARY_EMPTY_TITLE(), i18n::LIBRARY_EMPTY_BODY()).into_any_element()
    } else if count == 0 {
        empty_state(
            i18n::LIBRARY_NO_MATCH_TITLE(),
            i18n::LIBRARY_NO_MATCH_BODY(),
        )
        .into_any_element()
    } else {
        let entries = visible_entries;
        let on_play = on_play_library.clone();
        let on_favorite = on_toggle_favorite.clone();
        let on_add = on_add_library_to_queue.clone();
        let on_next = on_play_next_library.clone();
        let on_reveal = on_reveal_library.clone();
        let on_remove = on_remove_library.clone();
        uniform_list("library-list", entries.len(), move |range, _window, _cx| {
            range
                .filter_map(|index| {
                    entries.get(index).map(|entry| {
                        library_row(
                            entry,
                            on_play.clone(),
                            on_favorite.clone(),
                            on_add.clone(),
                            on_next.clone(),
                            on_reveal.clone(),
                            on_remove.clone(),
                        )
                    })
                })
                .collect::<Vec<AnyElement>>()
        })
        .flex_1()
        .min_h(size_px(0.0))
        .into_any_element()
    };

    let search_border = if search_active {
        theme.accent()
    } else {
        theme.border()
    };
    let search_bg = if search_active {
        theme.bg_card()
    } else {
        theme.bg_secondary()
    };
    let clear_search_id = SharedString::from("library-search-clear");
    // Always paint through the same canvas so focus never swaps a static text
    // node for a shaped line (that swap was shifting the glyph baseline up).
    let search_content: AnyElement = search_input;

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
                            None,
                            true,
                            theme,
                            on_open_files,
                        ))
                        .child(scan_button(
                            "library-scan-music",
                            i18n::BTN_SCAN_MUSIC(),
                            None,
                            !scanning,
                            theme,
                            on_scan_music,
                        ))
                        .child(scan_button(
                            "library-scan-demo",
                            i18n::BTN_SCAN_DEMO(),
                            None,
                            !scanning,
                            theme,
                            on_scan_demo,
                        ))
                        .child(scan_button(
                            "library-choose-folder",
                            i18n::BTN_CHOOSE_FOLDER(),
                            None,
                            !scanning,
                            theme,
                            on_choose_folder,
                        ))
                        .child(scan_button(
                            "library-cancel-scan",
                            i18n::BTN_CANCEL_SCAN(),
                            None,
                            scanning,
                            theme,
                            on_cancel_scan,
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
                    None,
                    true,
                    theme,
                    on_paste_url,
                ))
                .child(scan_button(
                    "library-play-url",
                    i18n::BTN_PLAY_STREAM(),
                    None,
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
                .when_some(progress_label, |row, label| {
                    row.child(
                        div()
                            .text_size(font_size(FONT_CAPTION))
                            .text_color(theme.text_muted())
                            .child(label),
                    )
                })
                .when(scanning, |row| {
                    row.child(loading_inline(theme, ICON_SIZE - 2.0))
                })
                .when_some(progress_ratio, |row, ratio| {
                    row.child(scan_progress_bar(ratio, theme))
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(space(SPACE_2))
                .child(
                    div()
                        .id("library-search-field")
                        .relative()
                        .flex()
                        .flex_1()
                        .min_w(size_px(0.0))
                        .h(size_px(SEARCH_FIELD_H))
                        .items_center()
                        .gap(space(SPACE_2))
                        .pl(space(SPACE_3))
                        .pr(space(SPACE_2))
                        .rounded(radius(RADIUS_MD))
                        .bg(search_bg)
                        .text_size(font_size(FONT_CAPTION))
                        .line_height(size_px(CONTROL_ICON_SIZE))
                        .border_1()
                        .border_color(search_border)
                        .overflow_hidden()
                        .cursor(gpui::CursorStyle::IBeam)
                        // Root mouse_down ignores hits inside `library_search_bounds`,
                        // so on_click can begin editing without a blur/refocus fight.
                        .on_click({
                            let on_search = on_search.clone();
                            move |event, window, cx| on_search(event, window, cx)
                        })
                        .child(
                            canvas(
                                move |bounds, window, cx| {
                                    on_search_bounds(bounds, window, cx);
                                },
                                |_bounds, (), _window, _cx| {},
                            )
                            .absolute()
                            .size_full(),
                        )
                        .child(icon(
                            IconName::Search,
                            if search_active {
                                theme.accent()
                            } else {
                                theme.text_muted()
                            },
                            ICON_MD,
                        ))
                        .child(search_content)
                        // Always reserve the trailing slot so focus never shrinks
                        // the canvas; only show the clear control when there is text.
                        .child({
                            let clear = on_clear_search.clone();
                            let tip: SharedString = i18n::TIP_LIBRARY_CLEAR_SEARCH().into();
                            let tip_view = tip.clone();
                            let show_clear = !query.is_empty();
                            div()
                                .id(clear_search_id)
                                .aria_label(tip)
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .w(size_px(SEARCH_CLEAR_HIT))
                                .h(size_px(SEARCH_CLEAR_HIT))
                                .rounded(radius(RADIUS_MD))
                                .border_1()
                                .border_color(theme.transparent())
                                .when(show_clear, |btn| {
                                    btn.focusable()
                                        .tab_stop(true)
                                        .focus_visible(|style| style.border_color(theme.accent()))
                                        .cursor_pointer()
                                        .hover(|style| style.bg(theme.bg_tertiary()))
                                        .tooltip(move |_, cx| {
                                            TextTooltip::view(tip_view.clone(), cx)
                                        })
                                        .on_click(move |event, window, cx| clear(event, window, cx))
                                        .child(icon(IconName::X, theme.text_muted(), ICON_SM))
                                })
                        }),
                )
                .child(filter_chip(
                    "library-filter-all",
                    i18n::LIBRARY_FILTER_ALL(),
                    filter == LibraryFilter::All,
                    theme,
                    on_filter_all,
                ))
                .child(filter_chip(
                    "library-filter-favorites",
                    i18n::LIBRARY_FILTER_FAVORITES(),
                    filter == LibraryFilter::Favorites,
                    theme,
                    on_filter_favorites,
                ))
                .child(scan_button(
                    "library-sort",
                    sort.label(),
                    Some(i18n::TIP_LIBRARY_SORT()),
                    true,
                    theme,
                    on_sort_cycle,
                )),
        )
        .child(body)
}

fn filter_chip(
    id: &'static str,
    label: &'static str,
    selected: bool,
    theme: Theme,
    on_click: ClickHandler,
) -> impl IntoElement {
    div()
        .id(id)
        .px(space(SPACE_3))
        .py(space(SPACE_2))
        .rounded(radius(RADIUS_MD))
        .bg(if selected {
            theme.accent()
        } else {
            theme.bg_tertiary()
        })
        .border_1()
        .border_color(if selected {
            theme.accent()
        } else {
            theme.bg_tertiary()
        })
        .focusable()
        .tab_stop(true)
        .focus_visible(|style| style.border_1().border_color(theme.accent()))
        .text_size(font_size(FONT_CAPTION))
        .text_color(if selected {
            theme.on_accent()
        } else {
            theme.text_secondary()
        })
        .cursor_pointer()
        .hover(|style| style.opacity(0.9))
        .active(|style| style.opacity(0.75))
        .on_click(move |event, window, cx| on_click(event, window, cx))
        .child(label)
}

fn scan_progress_bar(ratio: f32, theme: Theme) -> impl IntoElement {
    div()
        .w(size_px(SCAN_PROGRESS_W))
        .h(size_px(TRACK_HEIGHT_SCAN))
        .rounded(radius(RADIUS_MD))
        .bg(theme.bg_tertiary())
        .child(
            div()
                .w(size_px(SCAN_PROGRESS_W * ratio.clamp(0.0, 1.0)))
                .h(size_px(TRACK_HEIGHT_SCAN))
                .rounded(radius(RADIUS_MD))
                .bg(theme.accent()),
        )
}

fn sort_library_entries(entries: &mut [&LibraryEntryView], sort: LibrarySort) {
    match sort {
        LibrarySort::Default => {}
        LibrarySort::TitleAsc => entries.sort_by_key(|entry| entry.title.to_lowercase()),
        LibrarySort::TitleDesc => {
            entries.sort_by_key(|entry| std::cmp::Reverse(entry.title.to_lowercase()))
        }
        LibrarySort::DurationAsc => {
            entries.sort_by_key(|entry| entry.duration_secs.unwrap_or(u64::MAX))
        }
        LibrarySort::DurationDesc => {
            entries.sort_by_key(|entry| std::cmp::Reverse(entry.duration_secs))
        }
    }
}

fn filter_library_entries<'a>(
    entries: &'a [LibraryEntryView],
    query: &str,
    filter: LibraryFilter,
) -> Vec<&'a LibraryEntryView> {
    let normalized_query = query.trim().to_lowercase();
    entries
        .iter()
        .filter(|entry| filter == LibraryFilter::All || entry.is_favorite)
        .filter(|entry| {
            normalized_query.is_empty()
                || entry.title.to_lowercase().contains(&normalized_query)
                || entry.subtitle.to_lowercase().contains(&normalized_query)
        })
        .collect()
}

/// One library/catalog row: a clickable play area plus a sibling star button
/// (siblings rather than nested click targets so both actions stay independent).
pub(super) fn library_row(
    entry: &LibraryEntryView,
    on_play: IdClickHandler,
    on_toggle_favorite: IdClickHandler,
    on_add_to_queue: IdClickHandler,
    on_play_next: IdClickHandler,
    on_reveal: IdClickHandler,
    on_remove: IdClickHandler,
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
    let reveal_id = SharedString::from(format!("library-reveal-{id}"));
    let remove_id = SharedString::from(format!("library-remove-{id}"));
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
        theme.on_accent()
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
        .w_full()
        .h(size_px(LIBRARY_ROW_H))
        .pb(space(SPACE_2))
        .child(
            div()
                .flex()
                .w_full()
                .h_full()
                .items_center()
                .gap(space(SPACE_2))
                .pr(space(SPACE_2))
                .rounded(radius(RADIUS_MD))
                .bg(theme.bg_secondary())
                .border_1()
                .border_color(theme.border())
                .child(
                    div()
                        .id(play_id)
                        .aria_label(title.clone())
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(|style| style.border_1().border_color(theme.accent()))
                        .flex()
                        .flex_1()
                        .h_full()
                        .items_center()
                        .gap(space(SPACE_3))
                        .pl(space(SPACE_3))
                        .pr(space(SPACE_2))
                        .rounded(radius(RADIUS_MD))
                        .border_1()
                        .border_color(theme.transparent())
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
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .child(subtitle),
                                ),
                        )
                        .child(
                            div()
                                .flex_none()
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
                        .aria_label(star_tip.clone())
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(|style| style.border_1().border_color(theme.accent()))
                        .group(star_group.clone())
                        .relative()
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(size_px(CONTROL_HIT))
                        .h(size_px(CONTROL_HIT))
                        .rounded(radius(RADIUS_MD))
                        .bg(theme.bg_tertiary())
                        .border_1()
                        .border_color(theme.bg_tertiary())
                        .tooltip(move |_, cx| TextTooltip::view(star_tip.clone(), cx))
                        .hover(|style| {
                            if is_favorite {
                                style.bg(theme.bg_tertiary())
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
                .child(icon_button(
                    reveal_id,
                    IconName::FolderOpen,
                    i18n::TIP_REVEAL_IN_EXPLORER(),
                    theme.bg_tertiary(),
                    true,
                    move |event, window, cx| on_reveal(id, event, window, cx),
                ))
                .child(icon_button(
                    remove_id,
                    IconName::Trash2,
                    i18n::TIP_REMOVE_FROM_LIBRARY(),
                    theme.bg_tertiary(),
                    true,
                    move |event, window, cx| on_remove(id, event, window, cx),
                )),
        )
        .into_any_element()
}

fn scan_button(
    id: &'static str,
    label: &'static str,
    tooltip: Option<&'static str>,
    enabled: bool,
    theme: Theme,
    on_click: ClickHandler,
) -> impl IntoElement {
    let tip: Option<SharedString> = tooltip.map(Into::into);
    div()
        .id(id)
        .px(space(SPACE_3))
        .py(space(SPACE_2))
        .rounded(radius(RADIUS_MD))
        .bg(theme.bg_tertiary())
        .border_1()
        .border_color(theme.bg_tertiary())
        .text_size(font_size(FONT_BODY))
        .text_color(theme.text_primary())
        .opacity(if enabled { 1.0 } else { 0.4 })
        .when(enabled, |this| {
            this.focusable()
                .tab_stop(true)
                .focus_visible(|style| style.border_1().border_color(theme.accent()))
                .hover(|style| style.opacity(0.9))
                .active(|style| style.opacity(0.75))
                .cursor_pointer()
                .on_click(move |event, window, cx| on_click(event, window, cx))
        })
        .when(!enabled, |this| this.cursor_default())
        .when_some(tip, |this, tip| {
            this.tooltip(move |_, cx| TextTooltip::view(tip.clone(), cx))
        })
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(
        id: i64,
        title: &str,
        subtitle: &str,
        duration_secs: Option<u64>,
        is_favorite: bool,
    ) -> LibraryEntryView {
        LibraryEntryView {
            id,
            title: title.into(),
            subtitle: subtitle.into(),
            is_video: false,
            thumbnail: None,
            duration_label: String::new(),
            duration_secs,
            is_favorite,
        }
    }

    #[test]
    fn should_filter_library_by_title_artist_and_favorites() {
        let entries = [
            entry(1, "Yellow Submarine", "The Beatles", Some(160), true),
            entry(2, "Imagine", "John Lennon", Some(183), false),
            entry(3, "Submarine Dream", "Other Artist", None, false),
        ];

        let by_title = filter_library_entries(&entries, "  SUBMARINE ", LibraryFilter::All);
        assert_eq!(
            by_title.iter().map(|entry| entry.id).collect::<Vec<_>>(),
            [1, 3]
        );
        let by_artist = filter_library_entries(&entries, "beatles", LibraryFilter::All);
        assert_eq!(by_artist.len(), 1);
        assert_eq!(by_artist[0].id, 1);
        let favorites = filter_library_entries(&entries, "submarine", LibraryFilter::Favorites);
        assert_eq!(favorites.len(), 1);
        assert_eq!(favorites[0].id, 1);
    }

    #[test]
    fn should_sort_library_by_title_and_duration_with_unknown_last() {
        let entries = [
            entry(1, "bravo", "", Some(300), false),
            entry(2, "Alpha", "", None, false),
            entry(3, "charlie", "", Some(120), false),
        ];
        let mut title = entries.iter().collect::<Vec<_>>();
        sort_library_entries(&mut title, LibrarySort::TitleAsc);
        assert_eq!(
            title.iter().map(|entry| entry.id).collect::<Vec<_>>(),
            [2, 1, 3]
        );
        sort_library_entries(&mut title, LibrarySort::TitleDesc);
        assert_eq!(
            title.iter().map(|entry| entry.id).collect::<Vec<_>>(),
            [3, 1, 2]
        );

        let mut duration = entries.iter().collect::<Vec<_>>();
        sort_library_entries(&mut duration, LibrarySort::DurationAsc);
        assert_eq!(
            duration.iter().map(|entry| entry.id).collect::<Vec<_>>(),
            [3, 1, 2]
        );
        sort_library_entries(&mut duration, LibrarySort::DurationDesc);
        assert_eq!(
            duration.iter().map(|entry| entry.id).collect::<Vec<_>>(),
            [1, 3, 2]
        );
    }
}
