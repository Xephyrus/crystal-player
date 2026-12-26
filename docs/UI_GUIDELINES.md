# UI Guidelines

GPUI is the only desktop UI framework. Theme and layout tokens must stay centralized under `crates/crystal-player-ui/src/theme/`. Full agent rules: [AGENTS.md](../AGENTS.md) §5.

## Locale and branding

- **Default chrome language is Simplified Chinese.** Visible labels/tooltips live in `crystal-player-ui::i18n` (`i18n/zh.rs`). Domain `PlaybackState::label()` / `NavigationSection::label()` stay English for tests and logs; UI maps them through `i18n::playback_state_label` / `nav_label`.
- **Brand**: sidebar shows `resources/images/logo.png` (via `resolve_brand_logo_path`) plus「水晶播放器」; OS title bar uses `APP_WINDOW_TITLE`（水晶播放器）.
- **Icons**: transport / nav / favorites / window chrome use vendored Lucide SVG paths under `components/icons/` (ISC-style), rendered with GPUI `svg().data` via `Icon` / `IconButton`. Do not add npm/icon-font frameworks. Control-bar transport keys are **icon + Chinese tooltip**; sidebar is **icon + short Chinese label**. Favorites use Lucide **star** / **star-filled** / **star-off** (never heart glyphs). **Do not use plain text characters as icons** (`☆` / `★` / emoji / ASCII art) — if an action needs a glyph, vendor a Lucide path and expose it through `IconName`. Labels next to icons are fine; text must not *replace* the icon.

## Shell layout

```text
┌────────────────────────────────────────────────┐
│ 水晶播放器（拖拽区）          ─  □  ×（深色 Tooltip） │
├────────────┬───────────────────────────────────┤
│ 侧栏图标导航 │ 主视图 / Player 视频舞台              │
│ 首页 …     │ （HWND 铺满舞台 + keepaspect；条末全屏） │
├────────────┴───────────────────────────────────┤
│ 进度轨 · 图标传输键 · 音量轨（中文 Tooltip）         │
└────────────────────────────────────────────────┘
```

Transparent titlebar (`appears_transparent`) draws client caption buttons (min / max·restore / close) with standard Lucide `Minus` / `Square` / `Copy` / `X` glyphs (16px inside a 46px hit target). Caption hit targets **omit** `WindowControlArea` so Windows does not stack a second system tooltip on top of our dark `TextTooltip`. Close uses the same transparent idle background and theme text color as other captions; hover paints the red close background. GPUI's `zoom_window` only maximizes on Windows, so maximize / restore uses `platform::toggle_maximize_window` (`IsZoomed` + `ShowWindowAsync(SW_MAXIMIZE / SW_RESTORE)`), keeping icon and tooltip in sync. Settings: centered choice labels; appearance is **icon buttons** (Sun / Moon / Monitor / Sparkles → light / dark / system / default). Playback advance mode is a **single** setting; audio and video keep **separate** in-memory queues (`QueueLane`) so shuffle never mixes lanes.

Pages: Home, Player, Library, Playlist, History, Favorites, Settings — each under `views/<name>/` (or a single module per page while thin).

Phase 3.1–3.3 control bar: progress/volume tracks, stop/mute/seek/prev/next, speed cycle button, and `status_message` for failures. Action buttons get explicit stable IDs from the caller so Play/Pause, Mute/Unmute and speed label changes never change element identity or collide with sibling buttons. When `PlaybackSnapshot::is_load_pending` is true, the state reads「加载中…」and a cancel icon (`ctrl-cancel-load`, `PlaybackCommand::CancelLoad`) appears before「加载演示」. Progress/volume tracks support mouse-down and drag scrub (Phase 5.1; seek throttled). Player uses a flexible **video stage**: the embed HWND matches the full stage; mpv `keepaspect` + centered `video-align` letterboxes inside. No permanent cutout or reserved black band: windowed mode puts the GPUI transport below the stage with `player-inline-fullscreen` / `player-inline-exit-fullscreen` at the far right after the volume cluster. In immersive fullscreen the transport strip is hidden and absolutely positioned out of layout flow; pointer movement inside the bottom 100px hot-zone sets `immersive_chrome_visible`, which reveals the transparent strip and temporarily punches a matching full-width bottom strip in the native HWND so the GPUI controls can paint above libmpv; the immersive strip is a fixed-height bottom overlay with overflow hidden and `occlude`; an interruptible spring drives translate_y (enter k=320/c=32, exit k=380/c=36, real dt clamped to 1/30s with 4 substeps), content opacity maps `clamp((x-0.12)/0.68, 0, 1)` . The bar translate_y is `OVERLAY_CUTOUT_LOGICAL * (1 - progress)` and the native bottom cutout height is `OVERLAY_CUTOUT_LOGICAL * progress`, both using the same spring value so revealed area and controls open/close in the same frame with no leading or trailing black strip; occluding the overlay prevents fullscreen transport buttons (including speed) from clicking through to the stage play/pause toggle. Text controls such as `1.00x` use FONT_CAPTION and share the 32px CONTROL_HIT height with icon buttons. The fullscreen progress pump stays active so paused playback still polls the pointer. `Esc` is bound globally as a safety exit, and fullscreen toggles refocus the root shell so letter shortcuts keep working. Fullscreen/maximize hides the native plate while layout settles and paints `loading_overlay` so the transition is not a blank black gap. Audio keeps cover art (`resources/images/thumb-audio.png` optimized transparent PNG placeholder when no embedded/sidecar art). Stage click toggles play/pause; native host / mpv child windows are click-through (`WS_EX_TRANSPARENT`, `WM_NCHITTEST = HTTRANSPARENT`, frame recalculated with `SWP_FRAMECHANGED`). Playlist shows the session-restored in-memory queue (path-key upsert collapses duplicates on restore). True window fullscreen jumps to Player, hides the client title bar / sidebar / queue; Esc, F or the revealed exit button leaves fullscreen; keyboard shortcuts still work. Global shortcuts on `AppShell`: `Space` / arrows / `M` / `S` / `N` / `P` / `F` (toggle fullscreen) / `Esc` (exit fullscreen, global) / `[` `]` (speed) / `A` / `V` (audio / subtitle cycle); `Alt+1`…`Alt+7` navigate Home / Player / Library / Playlist / History / Favorites / Settings (leaving immersive fullscreen first for non-Player pages).

Library (Phase 4 / 5.1) shows the SQLite-backed local catalog with open/scan/folder actions plus a stream URL row (paste preview, not an editable text input). Scan status text includes imported/unchanged/skipped/pruned counts. Rows split into a clickable play area (`library-play-{id}`) plus a sibling Lucide star favorite toggle (`library-favorite-{id}`). Folder scan buttons disable while scanning; drive roots are refused. History / Favorites / empty states use Chinese copy from `i18n`. Messages live in `PlaybackSnapshot.library_message`.

Row types: Library / History / Home / queue render localized audio / video / stream badges. Queue file rows use the engine-confirmed lane as authoritative: an unknown suffix is optimistically audio until a load reports a video track, after which the row moves to the video lane and shows the video badge; `is_stream` comes from `MediaSource::Url` and streams keep the stream badge. Library / history still use the shared extension classifier. List/queue/history/home thumbnails share `media_thumb`: sidecar → embedded cover → ffmpeg frame → Windows Shell thumbnail fallback, then `sound.png` for local audio or a Lucide type icon for video/stream. The slow lane backfills missing video thumbnails at startup without re-probing durations; queue rows hydrate missing artwork from the library cache. Audio and video queues are separate lanes; the session snapshot records an explicit lane per row (legacy rows fall back to suffix classification) and restore re-selects the saved current item. Application-generated status copy uses `crystal-player-application::status_messages` with the active `UiLocale`; switching locale clears stale transient copy. Settings persist best-effort; a failed write still applies in memory but surfaces a localized `PlaybackCommandError::Settings` message in the control-bar status area. Do not hardcode visible English / Chinese in views.

## Design tokens

Colors (dark default):

| Token | Hex |
|-------|-----|
| BG_PRIMARY | `#111318` |
| BG_SECONDARY | `#191D24` |
| BG_TERTIARY | `#222833` |
| BG_CARD | `#1C2129` |
| TEXT_PRIMARY | `#F4F5F7` |
| TEXT_SECONDARY | `#A1A8B3` |
| TEXT_MUTED | `#6F7784` |
| ACCENT | `#4F8CFF` |
| BORDER | `#303743` |
| SUCCESS | `#35B779` |
| ERROR | `#F05D62` |

Spacing is a **4px grid** (`SPACE_1` … `SPACE_10`). Radii: SM 6 / MD 8 / LG 12 / XL 16.

Do not scatter hard-coded colors or spacing in views; map tokens through `Theme` helpers to GPUI types. Prefer named size tokens in `theme/sizes.rs` (and spacing/radius/typography) over raw `px` / `size_px` literals in shell and components; `size_px(0.0)` flex mins and unit-test geometry are fine.

## Components

```text
crystal-player-ui/src/
├── theme/
├── i18n/
├── layout/          # video contain helpers
├── shell/
├── views/
└── components/
    ├── icons/       # Lucide SVG path vendors
    ├── navigation/
    ├── player/
    └── common/      # empty_state, icon_button, tooltip
```

Component names: `icon_button`, `playback_controls` — never `MyButton` / `ButtonNew`.

Interaction states to cover: default, hover, active, focused, disabled, loading (when async). Empty lists need empty states; icon buttons need Chinese tooltips.

Control-bar icon/text controls expose hover tooltips (shortcut hints) and an active press opacity; common buttons add a `focus_visible` accent border with `focusable` / `tab_stop` for keyboard navigation (Tab order is still automatic, not manually audited screen by screen).

Long lists: Library / Favorites / History / Player·Playlist queue use `uniform_list` for visible-range rendering; Home recent (capped at 8) and Settings use `overflow_y_scroll` inside a `flex_1` + `min_h(0)` bounded container. Primary text buttons get a hover + active opacity press state. Playlist has two localized lane tabs with counts (`playlist-lane-audio` / `playlist-lane-video`) that switch the active queue view without loading media; Player's queue heading follows the active lane. If the active lane differs from the playing media's lane, EOF auto-advance is suppressed until the user switches back, so viewing another lane cannot start an unrelated item.

Queue rows expose sibling icon actions (`queue-play-next-{n}`, `queue-move-up-{n}`, `queue-move-down-{n}`, `queue-remove-{n}`) with localized tooltips and disabled states; Library/Favorites/History rows expose `ListPlus` add-to-queue and `SkipForward` play-next actions. Keep row action buttons as siblings of the clickable play area so clicks do not bubble into row playback. Successful queueing uses the control-bar status message (dispatch clears stale status before execution and preserves a success message written by the command).

Library toolbar: a click-to-focus search field (`library-search-field`) captures text keys only while `search_active && section == Library`; the root key context switches from `CrystalPlayerShell` to `CrystalPlayerSearch` so global playback bindings do not consume typed letters. Enter commits the query, Esc or the X button clears/exits; `library-filter-all` / `library-filter-favorites` and the cycling `library-sort` button filter/sort the immutable snapshot in the view. When a query or filter is active the heading shows `visible/total`; no matches use `LIBRARY_NO_MATCH_*` instead of the empty-library copy. Sorting modes: default, title A→Z / Z→A, duration short→long / long→short with unknown durations last.

Library scan feedback: while `is_scanning`, the status row shows a localized phase label (`scan_progress_enumerating` / `scan_progress_probing`) plus a 160×4 progress bar during probing, and the header exposes `library-cancel-scan` (`PlaybackCommand::CancelLibraryScan`). The scanner callback is coalesced through a shared mutex snapshot, so no per-file event backlog accumulates; cancellation marks `inventory_complete = false` and callers must skip upsert/prune on a cancelled result.

Error copy: every user-visible status assignment goes through `crystal_player_application::status_messages::user_error` (or the engine startup/runtime helpers), never `error.to_string()` directly. Structured `PlaybackCommandError` categories have localized Chinese / English headlines; known validation details (URL checks, scan roots, empty selection, already-running scan, pending media load, demo missing) are fully translated, and unusual raw diagnostics remain only as a suffix for troubleshooting. Logs keep the original English error via `warn!`.

Input entry points: the root `div` has `.on_drop(...)` receiving GPUI `ExternalPaths`; `AppShell::open_dropped_files` forwards the paths to `OpenPaths` (the same filtering / async validation as Open Files). `startup::startup_paths_from_args` ignores option-like arguments, and `AppShell::open_startup_paths` dispatches positional files after the window is created. A drag-over visual overlay is not implemented yet; the normal loading spinner / status copy appears once the drop starts loading.

Track controls live below the Player stage (non-immersive only): `player-audio-track` cycles among audio tracks when more than one exists, `player-subtitle-track` cycles Off → subtitle 1 → … → Off, and `player-add-subtitle` opens the subtitle file picker. Labels prefer title, then language, then `#index`; external tracks append `· ext`. Buttons are rendered only when the backend reports matching tracks (or when media is loaded for the Add-subtitle action), so Mock / unsupported backends keep the Player clean.

Performance / accessibility: Library, Favorites, History, and the queue list use `gpui::uniform_list` (`library-list`, `favorites-list`, `history-list`, `queue-list`) and only render visible index ranges; rows must stay uniform height (subtitle text truncates to one line, History/Queue rows include spacing margins; Queue title text uses min_w(0) + ellipsis so audio/video badges stay next to the title without overlapping the 32px queue action buttons; Library / History / Favorites keep the original badge-adjacent-to-title layout). Home recent (capped at 8) and Settings remain scroll containers. Icon-only buttons expose their tooltip as `aria_label`; queue / History row select areas and Library/Favorites row play areas expose the title. Major buttons add `.focusable().tab_stop(true).focus_visible(...)` with an accent border; GPUI synthesizes `ClickEvent::Keyboard` for Enter/Space on focused click elements. Tab order is automatic (not manually audited per screen).

Brand / errors / thumbnails (latest pass): the sidebar wordmark is per-glyph gradient text from ice blue (`#D8F4FF`) to deep slate (`#526273`) using `StyledText::with_highlights` (with a darker light-theme range), with no underline decoration; the titlebar wordmark remains plain `theme.text_secondary()` text. User-visible errors use a top-right toast stack (`toast-host`): error border/icon uses `theme.error()` + `CircleAlert`, informational uses accent + `Info`; repeat messages coalesce (`×N`), only three are shown with an overflow counter and dismiss-all action. AppState carries `status_is_error`; the old inline red status text in the bottom control bar is removed.

Missing local files: playing / resuming a library or history item first checks the local path; a missing file removes matching library/history rows and resume state, queues SQLite deletion via `RemoveMediaByPath` / `DeleteHistory`, and reports localized `MissingFile`. `library-reveal-{id}` (Lucide `FolderOpen`) in Library/Favorites reveals the file in Explorer; if the path has disappeared the same cleanup runs instead. Video current-frame cover capture uses `player-capture-cover` (Lucide Camera) -> `CaptureFrameAsCover` -> mpv `screenshot-to-file <png> video`, stores a PNG under the app cover cache and persists via `SetThumbnail`.

Placeholders / queue hover: `resources/images/thumb-video.png` and `thumb-audio.png` are 256×256 optimized RGBA PNGs generated from logo.png / sound.png with transparent margins preserved (corner alpha 0), used for missing list covers and for the idle Player 200px triangle-logo placeholder. Queue rows show the filename in an in-panel hover tip (`queue-title-tip-{index}`) inside the thumbnail/title select area, anchored to the RIGHT of the 44px thumbnail and aligned with the title column. The tip is bounded to the title area (never covers the four action buttons), capped at 56px height / 3 lines × 11 chars with `…` overflow elision, and always opens toward the queue content instead of using GPUI's native tooltip (which flips left into the video stage near the right edge). The thumbnail/title keep the full filename in `aria_label`.

Seek: libmpv sets `hr-seek=yes` and `hr-seek-framedrop=yes` (drop frames before the target so they are not painted into the HWND). Seeks send `seek <seconds> absolute+exact`. Decoder flush is owned by libmpv — the app does not call FFmpeg `avcodec_flush_buffers` directly. Video presents via HWND `vo=gpu`, not GPUI `RenderImage`.

Latest issues pass: video scan now probes real duration (`probe_video_duration`: Windows Shell `PKEY_Media_Duration`, ffmpeg banner fallback) and startup backfills existing video rows with `duration IS NULL`; `RemoveLibraryItem` unregisters a library row without touching the file (Trash button `library-remove-{id}` in Library/Favorites, history kept); `PlaybackAdvanceMode::Loop` wraps to the first queue item at EOF; the Library search field uses GPUI `EntityInputHandler` + paint-time `window.handle_input` for Chinese IME and caret/selection (do not insert `key_char` again in keydown; the painted caret blinks 530ms on/off, resets to visible on edits/moves, and hides while a selection exists; the 36px search card follows HTML input focus semantics: bg_card + accent border and blinking caret only while focused, plain border/bg + static text on blur while the value/filter is retained; placeholder and value share FONT_CAPTION 12px in a fixed 18px line box vertically centered, with a 16px search icon and inline 24px clear button); the titlebar wordmark is plain `text_secondary()` while only the sidebar keeps the gradient; light mode uses a darker accent (`LIGHT_ACCENT=#2E6BD6`), darker text/border tokens and `theme.on_accent()` white foreground for accent backgrounds, with a dark-cyan→slate gradient on the light sidebar wordmark.

## State

- Shared playback/navigation: `AppState` in application layer (`Box<dyn MediaEngine>` + optional status message).
- UI reads `PlaybackSnapshot`; it does not own a parallel play/pause boolean.
- `AppShell` runs a ~250 ms timer pump while the snapshot is `is_playing() || is_scanning || is_refreshing`. Each tick calls `playback_snapshot()` and `cx.notify()`, including the final tick that leaves that active set, so progress, `Ended`/`Paused`, scan completion and dirty-triggered library/history cache refreshes repaint. The pump stops itself once none of the conditions hold.
- Page-local UI only in the view.
- No libmpv / SQLite access from components.

## Known limitations (current)

- Letter shortcuts are bound with the `CrystalPlayerShell` key context; Library search switches to the isolated `CrystalPlayerSearch` context so typing letters does not trigger playback shortcuts. Other editable fields should follow the same context pattern.
- Windows video surface (Phase 5.2): Player stage hosts a full-stage child HWND; mpv `keepaspect` letterboxes; overlay cutout via `SetWindowRgn`. See ADR-002. `layout::contain_video_bounds` remains available for non-HWND layout math.
- Cover resolution runs on the GPUI background executor for the current track (and on the scan/upsert background lanes for library work); results are cached per path for the app session.
- Library folder scanning covers lofty-supported local audio containers plus recognized video extensions (sidecar/embedded/ffmpeg/Shell covers; duration unknown until playback). Control-bar Tooltip/Active/Focus ring are in place for the common buttons.
