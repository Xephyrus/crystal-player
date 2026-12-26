//! Library search text input: native IME/Chinese input, selection and caret.
//!
//! GPUI routes `WM_CHAR` and IME composition through the focused
//! `EntityInputHandler` registered during paint. The previous key_char-only
//! handler could not receive Chinese IME commits and had no caret. This module
//! adapts the GPUI input example to AppShell's inline Library search field.

use super::AppShell;
use crate::theme::{FONT_CAPTION, SEARCH_LINE_H, SEARCH_TEXT_H, Theme, font_size, size_px};
use gpui::{
    Bounds, ClipboardItem, Context, ElementInputHandler, Entity, EntityInputHandler, FocusHandle,
    IntoElement, Pixels, SharedString, TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window,
    canvas, fill, point, prelude::*, px, size,
};
use std::ops::Range;
use std::time::{Duration, Instant};

const MAX_SEARCH_CHARS: usize = 120;

impl EntityInputHandler for AppShell {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let start = search_utf16_to_byte(&self.library_query, range_utf16.start);
        let end = search_utf16_to_byte(&self.library_query, range_utf16.end);
        actual_range.replace(
            search_byte_to_utf16(&self.library_query, start)
                ..search_byte_to_utf16(&self.library_query, end),
        );
        Some(self.library_query[start..end].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: search_byte_to_utf16(&self.library_query, self.library_search_selection.start)
                ..search_byte_to_utf16(&self.library_query, self.library_search_selection.end),
            reversed: self.library_search_reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.library_search_marked_range.as_ref().map(|range| {
            search_byte_to_utf16(&self.library_query, range.start)
                ..search_byte_to_utf16(&self.library_query, range.end)
        })
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.library_search_marked_range.take().is_some() {
            window.notify_text_input_changed(&self.focus_handle);
            cx.notify();
        }
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.library_search_input_replace(range_utf16, new_text, None, false, window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.library_search_input_replace(
            range_utf16,
            new_text,
            new_selected_range_utf16,
            true,
            window,
            cx,
        );
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let bounds = self.library_search_text_bounds.unwrap_or(element_bounds);
        let content = self.library_query.clone();
        let scroll = px(self.library_search_scroll_x);
        if content.is_empty() {
            return Some(Bounds::new(
                point(bounds.left(), bounds.top()),
                size(px(1.0), bounds.size.height),
            ));
        }
        let style = window.text_style();
        let run = TextRun {
            len: content.len(),
            font: style.font(),
            color: style.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line =
            window
                .text_system()
                .shape_line(content.clone().into(), px(FONT_CAPTION), &[run], None);
        let start = search_utf16_to_byte(&content, range_utf16.start);
        let end = search_utf16_to_byte(&content, range_utf16.end);
        let x0 = line.x_for_index(start.min(content.len())) - scroll;
        let x1 = line
            .x_for_index(end.min(content.len()))
            .max(x0 + scroll + px(1.0))
            - scroll;
        Some(Bounds::from_corners(
            point(bounds.left() + x0, bounds.top()),
            point(bounds.left() + x1, bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<Pixels>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let bounds = self.library_search_text_bounds?;
        let content = self.library_query.clone();
        if content.is_empty() {
            return Some(0);
        }
        let style = window.text_style();
        let run = TextRun {
            len: content.len(),
            font: style.font(),
            color: style.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line =
            window
                .text_system()
                .shape_line(content.clone().into(), px(FONT_CAPTION), &[run], None);
        let local_x = point.x - bounds.left() + px(self.library_search_scroll_x);
        let byte_index = line.closest_index_for_x(local_x);
        Some(search_byte_to_utf16(&content, byte_index))
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start = search_utf16_to_byte(&self.library_query, range_utf16.start);
        let end = search_utf16_to_byte(&self.library_query, range_utf16.end);
        self.library_search_selection = start.min(end)..start.max(end);
        self.library_search_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.library_query.encode_utf16().count())
    }

    fn accepts_text_input(&self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        self.library_search_active
    }
}

impl AppShell {
    fn library_search_resolve_range(&self, range_utf16: Option<Range<usize>>) -> Range<usize> {
        if let Some(range_utf16) = range_utf16 {
            let start = search_utf16_to_byte(&self.library_query, range_utf16.start);
            let end = search_utf16_to_byte(&self.library_query, range_utf16.end);
            start.min(end)..start.max(end)
        } else if let Some(marked) = &self.library_search_marked_range {
            marked.clone()
        } else {
            self.library_search_selection.clone()
        }
    }

    fn library_search_input_replace(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_utf16: Option<Range<usize>>,
        mark: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.library_search_resolve_range(range_utf16);
        self.library_search_apply(range, new_text, new_selected_utf16, mark, window, cx);
    }

    fn library_search_apply(
        &mut self,
        range: Range<usize>,
        new_text: &str,
        new_selected_utf16: Option<Range<usize>>,
        mark: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let len = self.library_query.len();
        let mut start = range.start.min(len);
        while start > 0 && !self.library_query.is_char_boundary(start) {
            start -= 1;
        }
        let mut end = range.end.min(len);
        while end < len && !self.library_query.is_char_boundary(end) {
            end += 1;
        }
        if end < start {
            end = start;
        }

        let cleaned: String = new_text
            .chars()
            .filter_map(|ch| {
                if ch == '\r' || ch == '\n' || ch == '\t' {
                    Some(' ')
                } else if ch.is_control() {
                    None
                } else {
                    Some(ch)
                }
            })
            .collect();
        let prefix_chars = self.library_query[..start].chars().count();
        let suffix_chars = self.library_query[end..].chars().count();
        let allowed = MAX_SEARCH_CHARS.saturating_sub(prefix_chars + suffix_chars);
        let cleaned: String = cleaned.chars().take(allowed).collect();

        self.library_query.replace_range(start..end, &cleaned);
        let inserted_end = start + cleaned.len();
        if mark && !cleaned.is_empty() {
            self.library_search_marked_range = Some(start..inserted_end);
        } else {
            self.library_search_marked_range = None;
        }
        let inserted_utf16 = cleaned.encode_utf16().count();
        let (selected_start, selected_end) = if mark {
            let selected = new_selected_utf16.unwrap_or(inserted_utf16..inserted_utf16);
            (
                selected.start.min(inserted_utf16),
                selected
                    .end
                    .min(inserted_utf16)
                    .max(selected.start.min(inserted_utf16)),
            )
        } else {
            (inserted_utf16, inserted_utf16)
        };
        self.library_search_selection = start + search_utf16_to_byte(&cleaned, selected_start)
            ..start + search_utf16_to_byte(&cleaned, selected_end);
        self.library_search_reversed = false;
        self.reset_library_search_caret();

        window.notify_text_input_changed(&self.focus_handle);
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn library_search_prev_boundary(&self, offset: usize) -> usize {
        let offset = offset.min(self.library_query.len());
        self.library_query[..offset]
            .char_indices()
            .next_back()
            .map(|(index, _)| index)
            .unwrap_or(0)
    }

    fn library_search_next_boundary(&self, offset: usize) -> usize {
        let offset = offset.min(self.library_query.len());
        self.library_query[offset..]
            .chars()
            .next()
            .map(|ch| offset + ch.len_utf8())
            .unwrap_or(self.library_query.len())
    }

    pub(super) fn library_search_move_to(
        &mut self,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut offset = offset.min(self.library_query.len());
        while offset > 0 && !self.library_query.is_char_boundary(offset) {
            offset -= 1;
        }
        if self.library_search_marked_range.take().is_some() {
            window.notify_text_input_changed(&self.focus_handle);
        }
        self.library_search_selection = offset..offset;
        self.library_search_reversed = false;
        self.reset_library_search_caret();
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    pub(super) fn library_search_select_to(
        &mut self,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut offset = offset.min(self.library_query.len());
        while offset > 0 && !self.library_query.is_char_boundary(offset) {
            offset -= 1;
        }
        if self.library_search_reversed {
            self.library_search_selection.start = offset;
        } else {
            self.library_search_selection.end = offset;
        }
        if self.library_search_selection.end < self.library_search_selection.start {
            self.library_search_reversed = !self.library_search_reversed;
            self.library_search_selection =
                self.library_search_selection.end..self.library_search_selection.start;
        }
        self.reset_library_search_caret();
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    pub(super) fn library_search_cursor_offset(&self) -> usize {
        if self.library_search_reversed {
            self.library_search_selection.start
        } else {
            self.library_search_selection.end
        }
    }

    pub(super) fn library_search_previous_boundary(&self) -> usize {
        self.library_search_prev_boundary(self.library_search_cursor_offset())
    }

    pub(super) fn library_search_next_boundary_offset(&self) -> usize {
        self.library_search_next_boundary(self.library_search_cursor_offset())
    }

    pub(super) fn library_search_backspace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(range) = self.library_search_marked_range.clone().or_else(|| {
            (!self.library_search_selection.is_empty())
                .then(|| self.library_search_selection.clone())
        }) {
            self.library_search_apply(range, "", None, false, window, cx);
            return;
        }
        let end = self.library_search_selection.end;
        let start = self.library_search_prev_boundary(end);
        if start != end {
            self.library_search_apply(start..end, "", None, false, window, cx);
        }
    }

    pub(super) fn library_search_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(range) = self.library_search_marked_range.clone().or_else(|| {
            (!self.library_search_selection.is_empty())
                .then(|| self.library_search_selection.clone())
        }) {
            self.library_search_apply(range, "", None, false, window, cx);
            return;
        }
        let start = self.library_search_selection.end;
        let end = self.library_search_next_boundary(start);
        if start != end {
            self.library_search_apply(start..end, "", None, false, window, cx);
        }
    }

    pub(super) fn library_search_select_all(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.library_search_marked_range = None;
        self.library_search_selection = 0..self.library_query.len();
        self.library_search_reversed = false;
        self.reset_library_search_caret();
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    pub(super) fn library_search_paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        self.library_search_input_replace(None, &text, None, false, window, cx);
    }

    pub(super) fn library_search_copy(&mut self, cx: &mut Context<Self>) {
        if !self.library_search_selection.is_empty() {
            let text = self.library_query[self.library_search_selection.clone()].to_string();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    pub(super) fn library_search_cut(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.library_search_selection.is_empty() {
            return;
        }
        self.library_search_copy(cx);
        let range = self.library_search_selection.clone();
        self.library_search_apply(range, "", None, false, window, cx);
    }

    /// Focus/activate the search field with the caret at the end.
    pub(super) fn prepare_library_search_input(&mut self, window: &mut Window) {
        let end = self.library_query.len();
        self.library_search_selection = end..end;
        self.library_search_reversed = false;
        self.library_search_marked_range = None;
        self.reset_library_search_caret();
        window.notify_text_input_changed(&self.focus_handle);
        window.request_virtual_keyboard();
    }

    fn reset_library_search_caret(&mut self) {
        self.search_caret_phase_start = Instant::now();
        self.search_caret_visible = true;
    }

    /// Starts the caret blink task for the current Library search session.
    ///
    /// Visibility is derived from elapsed time since the last edit so typing
    /// restarts a solid caret phase without spawning a new task per keystroke.
    pub(super) fn start_library_search_caret_blink(&mut self, cx: &mut Context<Self>) {
        self.search_caret_generation = self.search_caret_generation.wrapping_add(1);
        let generation = self.search_caret_generation;
        self.reset_library_search_caret();
        self._search_caret_task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(70))
                    .await;
                let keep_going = this
                    .update(cx, |this, cx| {
                        if this.search_caret_generation != generation
                            || !this.is_library_search_typing()
                        {
                            return false;
                        }
                        let elapsed_ms = this.search_caret_phase_start.elapsed().as_millis();
                        let visible = search_caret_visible_at(elapsed_ms);
                        if this.search_caret_visible != visible {
                            this.search_caret_visible = visible;
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        });
    }

    /// Clear transient selection/IME state when search mode ends.
    pub(super) fn blur_library_search(&mut self, window: &Window) {
        self.library_search_active = false;
        self.library_search_marked_range = None;
        self.search_caret_generation = self.search_caret_generation.wrapping_add(1);
        self.search_caret_visible = false;
        self.library_search_scroll_x = 0.0;
        let end = self.library_query.len();
        self.library_search_selection = end..end;
        self.library_search_reversed = false;
        window.notify_text_input_changed(&self.focus_handle);
        window.notify_text_selection_changed(&self.focus_handle);
    }

    /// Ends editing (Enter/Escape or an outside click) and repaints.
    pub(super) fn finish_library_search_input(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.blur_library_search(window);
        cx.notify();
    }
}

fn search_byte_to_utf16(text: &str, byte_offset: usize) -> usize {
    text[..byte_offset.min(text.len())].encode_utf16().count()
}

fn search_utf16_to_byte(text: &str, utf16_offset: usize) -> usize {
    let mut utf16 = 0;
    let mut byte = 0;
    for ch in text.chars() {
        if utf16 >= utf16_offset {
            break;
        }
        utf16 += ch.len_utf16();
        byte += ch.len_utf8();
    }
    byte
}

fn search_caret_visible_at(elapsed_ms: u128) -> bool {
    (elapsed_ms % 1060) < 530
}

/// Exact bounds hit-test for the Library search field (no scrub track pad).
pub(super) fn point_in_bounds(bounds: Bounds<Pixels>, position: gpui::Point<Pixels>) -> bool {
    position.x >= bounds.origin.x
        && position.y >= bounds.origin.y
        && position.x <= bounds.origin.x + bounds.size.width
        && position.y <= bounds.origin.y + bounds.size.height
}

/// Keeps the caret (or selection edge) inside the visible text canvas.
pub(super) fn search_scroll_for_caret(
    caret_x: f32,
    view_width: f32,
    line_width: f32,
    current_scroll: f32,
) -> f32 {
    let view_width = view_width.max(1.0);
    let max_scroll = (line_width - view_width).max(0.0);
    let pad = 8.0;
    let mut scroll = current_scroll.clamp(0.0, max_scroll);
    if caret_x - scroll > view_width - pad {
        scroll = caret_x - (view_width - pad);
    }
    if caret_x - scroll < pad {
        scroll = caret_x - pad;
    }
    scroll.clamp(0.0, max_scroll)
}

/// Painted single-line search input with selection highlight and caret.
pub(super) fn library_search_canvas(
    view: Entity<AppShell>,
    focus_handle: FocusHandle,
    theme: Theme,
    placeholder: SharedString,
) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, (), window, cx| {
            view.update(cx, |this, _cx| {
                this.library_search_text_bounds = Some(bounds);
            });
            let (content, selection, marked, caret_visible, scroll_x, search_active, reversed) = {
                let input = view.read(cx);
                (
                    input.library_query.clone(),
                    input.library_search_selection.clone(),
                    input.library_search_marked_range.clone(),
                    input.search_caret_visible,
                    input.library_search_scroll_x,
                    input.library_search_active,
                    input.library_search_reversed,
                )
            };
            // Shell focus_handle stays focused for global shortcuts; only wire
            // IME / paint the caret while search editing is actually active.
            if search_active && focus_handle.is_focused(window) {
                window.handle_input(
                    &focus_handle,
                    ElementInputHandler::new(bounds, view.clone()),
                    cx,
                );
            }
            let is_empty = content.is_empty();
            let display: SharedString = if is_empty {
                placeholder.clone()
            } else {
                content.clone().into()
            };
            let style = window.text_style();
            let color = if is_empty {
                theme.text_muted()
            } else {
                theme.text_primary()
            };
            let run = TextRun {
                len: display.len(),
                font: style.font(),
                color: color.into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let runs = if !is_empty {
                if let Some(marked) = marked.filter(|range| !range.is_empty()) {
                    let mut runs = Vec::new();
                    if marked.start > 0 {
                        runs.push(TextRun {
                            len: marked.start,
                            ..run.clone()
                        });
                    }
                    runs.push(TextRun {
                        len: marked.end.saturating_sub(marked.start),
                        underline: Some(UnderlineStyle {
                            color: Some(run.color),
                            thickness: px(1.0),
                            wavy: false,
                        }),
                        ..run.clone()
                    });
                    if marked.end < display.len() {
                        runs.push(TextRun {
                            len: display.len() - marked.end,
                            ..run.clone()
                        });
                    }
                    runs
                } else {
                    vec![run]
                }
            } else {
                vec![run]
            };
            // Canvas paint does not install its own text style; use the same
            // explicit 12px metrics as the blurred placeholder/static value so
            // focusing can never enlarge either text.
            let font_size = px(FONT_CAPTION);
            let line = window
                .text_system()
                .shape_line(display, font_size, &runs, None);
            // Line box stays SEARCH_LINE_H (18); glyph metrics stay FONT_CAPTION (12).
            let line_height = px(SEARCH_LINE_H);
            // Vertically center the shaped line inside the fixed-height canvas,
            // independent of whether placeholder or typed text is shown.
            let text_top = bounds.top() + (bounds.size.height - line_height) * 0.5;
            let caret_byte = if is_empty {
                0
            } else if reversed {
                // Reversed selection's active edge is the start offset.
                selection.start.min(content.len())
            } else {
                selection.end.min(content.len())
            };
            let caret_x: f32 = line.x_for_index(caret_byte).into();
            let view_w: f32 = bounds.size.width.into();
            let line_w: f32 = line.width.into();
            let scroll = if is_empty {
                0.0
            } else {
                search_scroll_for_caret(caret_x, view_w, line_w, scroll_x)
            };
            view.update(cx, |this, _cx| {
                this.library_search_scroll_x = scroll;
            });
            let scroll_px = px(scroll);
            let text_origin = point(bounds.left() - scroll_px, text_top);
            if search_active && !is_empty && !selection.is_empty() {
                let start = line.x_for_index(selection.start.min(content.len())) - scroll_px;
                let end = line.x_for_index(selection.end.min(content.len())) - scroll_px;
                window.paint_quad(fill(
                    Bounds::from_corners(
                        point(bounds.left() + start, text_top),
                        point(bounds.left() + end, text_top + line_height),
                    ),
                    theme.accent().opacity(0.22),
                ));
            }
            let _ = line.paint(text_origin, line_height, TextAlign::Left, None, window, cx);
            if search_active
                && focus_handle.is_focused(window)
                && caret_visible
                && selection.is_empty()
            {
                let x = line.x_for_index(caret_byte) - scroll_px;
                window.paint_quad(fill(
                    Bounds::new(
                        point(bounds.left() + x, text_top),
                        size(px(1.25), line_height),
                    ),
                    theme.accent(),
                ));
            }
        },
    )
    .flex_1()
    .min_w(size_px(0.0))
    .h(size_px(SEARCH_TEXT_H))
    .line_height(size_px(SEARCH_LINE_H))
    .text_size(font_size(FONT_CAPTION))
    .overflow_hidden()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_convert_utf16_offsets_for_chinese_and_surrogate_pairs() {
        let text = "水晶ab😀";
        assert_eq!(search_byte_to_utf16(text, "水晶".len()), 2);
        assert_eq!(search_utf16_to_byte(text, 2), "水晶".len());
        let before_emoji = "水晶ab".len();
        assert_eq!(search_byte_to_utf16(text, before_emoji), 4);
        assert_eq!(search_utf16_to_byte(text, 4), before_emoji);
        assert_eq!(search_byte_to_utf16(text, text.len()), 6);
        assert_eq!(search_utf16_to_byte(text, 6), text.len());
    }

    #[test]
    fn should_blink_search_caret_with_visible_and_hidden_phases() {
        assert!(search_caret_visible_at(0));
        assert!(search_caret_visible_at(529));
        assert!(!search_caret_visible_at(530));
        assert!(!search_caret_visible_at(1059));
        assert!(search_caret_visible_at(1060));
    }

    #[test]
    fn should_hit_test_search_bounds_exactly() {
        let field = Bounds {
            origin: point(px(10.0), px(20.0)),
            size: size(px(100.0), px(36.0)),
        };
        assert!(point_in_bounds(field, point(px(10.0), px(20.0))));
        assert!(point_in_bounds(field, point(px(110.0), px(56.0))));
        assert!(!point_in_bounds(field, point(px(9.0), px(30.0))));
        assert!(!point_in_bounds(field, point(px(50.0), px(57.0))));
    }

    #[test]
    fn should_scroll_long_search_text_to_keep_caret_visible() {
        let view = 80.0;
        let line = 200.0;
        assert!((search_scroll_for_caret(10.0, view, line, 0.0) - 0.0).abs() < 0.001);
        let scrolled = search_scroll_for_caret(180.0, view, line, 0.0);
        assert!(
            scrolled > 90.0,
            "caret near end must scroll, got {scrolled}"
        );
        assert!(scrolled <= line - view + 0.001);
        let back = search_scroll_for_caret(20.0, view, line, scrolled);
        assert!(back < 20.0, "caret near start must scroll back, got {back}");
    }
}
