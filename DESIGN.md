# Mango Design Document

## 1. Product Purpose & Targets

**Mango** (`nsh-app-mango` `v1.9.0`) is a lightweight, high-performance native dual-platform (Desktop & Android) local manga & novel reader built on **Native Shell (NSH 0.12.0)**, **`Bento` (`v2.4.0`)**, and **`Mochi` (`v2.4.0`)**.

- **Desktop targets**: Windows, macOS, and Linux (`minSize: 900x600`, hidden `48px` native title bar, `200px` sidebar, system tray, pointer + keyboard-first workflow, bilingual `zh-CN` / `en-US`).
- **Mobile target (Android)**: Edge-to-Edge adaptive layout (`ViewportClass` + `LayoutMetrics::current()` + `effective_safe_insets()`), notch/cutout-aware compact top bar with collapsible search, floating 3-tab capsule dock (`Library` / `Favorites` / `Settings`) with scroll auto-hide and gesture-bar / R-corner clearance, `44pt` minimum touch targets, bottom `action_sheet` card actions, hardware back-stack handling (`on_back_press`), and file import (`.cbz`/`.zip`/`.epub`/`.txt`) into app-private library storage.
- **Visual family**: Follows the Bento Light & Dark design system (`theme.json`), `0.5rem` (`8px`) base radius, crisp `1pt` hairlines, 4pt spacing grid, and virtualized grids/lists for responsive browsing of large local libraries and multi-hundred-page CBZ/ZIP chapters.
- **Core tasks**:
  1. Scan local comic directories (folder-based chapters, flat single-chapter directories, mixed `.cbz`/`.zip` archives) and keep metadata/progress in `redb`.
  2. Browse, search, filter, sort, favorite, and batch-organize series in Library and Favorites views.
  3. Inspect series metadata, edit tags/summary/cover, and jump straight into chapters or resume from saved reading progress.
  4. Read pages in an immersive, distraction-free reader supporting Scroll and PageFlip (Single / Double / RTL), Fit modes (`Width` / `Height` / `Best` / `Actual`), zoom (`0.25x..=5.0x`) & pan, floating HUD, and keyboard navigation.

---

## 2. Design System & Semantic Tokens

All presentation colors in `src/` are consumed exclusively via `nsh_base::theme()` and `bento::ui` helpers (`bento::ui::color("...")`). Zero raw `rgb(0x...)` or hex literals exist in `src/`.

### Core & Reader Semantic Tokens (`theme.json`)

| Role | Light | Dark | Usage |
|---|---|---|---|
| `background` / `foreground` | `#f8fafd` / `#1f1f1f` | `#0e1117` / `#e3e3e3` | Main workspace surface & primary copy |
| `sidebar` / `sidebar-foreground` | `#f0f4f9` / `#1f1f1f` | `#111620` / `#e3e3e3` | Left navigation rail & title bar chrome |
| `card` / `card-foreground` | `#ffffff` / `#1f1f1f` | `#151b26` / `#e3e3e3` | Series cards, chapter cards, settings sections |
| `popover` / `popover-foreground` | `#ffffff` / `#1f1f1f` | `#1b2230` / `#e3e3e3` | Modals, context menus, floating notice toasts |
| `primary` / `primary-foreground` | `#1a73e8` / `#ffffff` | `#8ab4f8` / `#062e6f` | Primary CTA (Save, Continue Reading), active controls |
| `secondary` / `secondary-foreground` | `#e8eef7` / `#1f1f1f` | `#232d3f` / `#e3e3e3` | Secondary actions, metadata pills |
| `muted` / `muted-foreground` | `#f0f4f9` / `#444746` | `#1b2230` / `#9aa8be` | Subtle containers, helper copy, page counts |
| `accent` / `accent-foreground` | `#d3e3fd` / `#041e49` | `#25344d` / `#d3e3fd` | Selected sidebar item, active filter pills, hover washes |
| `destructive` / `destructive-foreground` | `#b3261e` / `#ffffff` | `#f28b82` / `#0e1117` | Remove directory, error feedback |
| `success` / `warning` / `info` | `#146c2e` / `#b06000` / `#0b57d0` | `#6dd58c` / `#fdd663` / `#7cacf8` | Completed / On Hold / Want to Read status semantics |
| `border` / `input` / `ring` | `#dbe3ef` / `#c4cfe0` / `#1a73e8` | `#2c374b` / `#36445c` / `#8ab4f8` | `1pt` hairlines, input frames, keyboard `focus_visible` rings |
| `scrim` | `#041e4970` | `#000000cc` | Modal backdrop |
| `reader-canvas` | `#090b10` | `#090b10` | Immersive reader viewport backdrop (always dark regardless of outer theme) |
| `reader-overlay` | `#111620e6` | `#111620e6` | Floating HUD bar, page pill, Page Jump, Quick Settings & Chapter Picker popovers |
| `reader-overlay-foreground` | `#f1f5f9` | `#f1f5f9` | Primary text & active icons inside reader overlays |
| `reader-overlay-muted` | `#94a3b8` | `#94a3b8` | Secondary labels & inactive icons inside reader overlays |
| `reader-overlay-border` | `#ffffff1a` | `#ffffff1a` | Hairline borders separating reader overlays from canvas |
| `star-active` | `#d97706` | `#fbbf24` | Favorited star indicator (`STAR_FILLED`) |

### Typography, Spacing & Radius Scale
- **Hierarchy**: Page title (`text_lg` Semibold), section title (`text_sm`/`text_base` Semibold), card title (`text_sm` Medium), body & form labels (`text_sm` / `text_xs`), counters & zoom (`text_xs`, `tabular_nums`).
- **Spacing**: 4pt scale (`gap_1`=4pt, `gap_2`=8pt, `gap_3`=12pt, `gap_4`=16pt, `p_5`=20pt, `p_6`=24pt).
- **Radii**: `theme().radius` (`8px`) on controls & popovers, `12px` (`rounded_xl`) on series cards & dialogs, `rounded_full` strictly on filter pills, status dots, tags, and the reader floating page pill.

---

## 3. Window & Screen Architecture

### Main Shell (Desktop & Android Adaptive)

```text
Desktop (Expanded / Medium):
+------------------------------------------------------------------------------+
| [logo-mark] Mango [v1.9.0]    [Route Title] [Scanning]   [Refresh][About][S/L/D] | 48px Title Bar
+--------------------+---------------------------------------------------------+
| Sidebar (200px)    | Active Workspace View (flex_1)                          |
|  - Library         |   - Library / Favorites: Continue Reading banner,       |
|  - Favorites       |     Filter pills, Sort controls, Batch bar (in Select), |
|  - Settings        |     `list()` responsive SeriesCard grid                 |
|                    |   - Detail: Toolbar (Back/Edit/Status/Star), Hero Cover |
|  ---               |     & Metadata, Continue Reading CTA, Inline Edit form, |
|  [Locale Toggle]   |     `list()` Chapter grid                               |
+--------------------+---------------------------------------------------------+

Android / Compact (Edge-to-Edge):
+------------------------------------+
| [Safe Top: Notch / Cutout Inset]   |
| [logo] Title     [⟳][🔍][🌐][ⓘ]   | mobile_top_bar_with_below
| [Collapsible Search Input]         |
+------------------------------------+
| Active Workspace (page_horizontal_padding + bottom_scroll_clearance)        |
|   - Library / Favorites: 3-col cards w/ 44pt Action Sheet button            |
|   - Detail: safe-area toolbar + stacked Hero + responsive Chapter grid      |
|   - Settings: Import Files (.cbz/.zip/.epub/.txt) + Manual Dir + Picker     |
|        +------------------------+  |
|        |  📚     ⭐      ⚙     |  | floating_dock (scroll auto-hide)
|        +------------------------+  |
| [Safe Bottom: Gesture Bar Inset]   |
+------------------------------------+
  Overlays: Mobile Action Sheet | Quick Edit | Cover Picker | About | Mobile-Aware Notice
```

### Immersive Reader (Full-Window Workspace Mode)

```text
+------------------------------------------------------------------------------+
| [Floating Top Bar (reader-overlay)]  < Back | Chapter v | << >> | Gear | [ ] | - [] X |
+------------------------------------------------------------------------------+
|                                                                              |
|  [Left Nav Zone]             Manga Page Canvas               [Right Nav Zone]|
|      ( < )                   (reader-canvas)                      ( > )      |
|                       Scroll strip OR PageFlip (1P/2P)                       |
|                       Zoom (0.25..=5.0) + Pan (drag)                         |
|                                                                              |
|                       [ Page N / M Pill (reader-overlay) ]                   |
+------------------------------------------------------------------------------+
  Popovers: Chapter Picker (top-left) | Quick Settings (Mode/Layout/Fit/RTL/Zoom)
```

### Screen Specifications

1. **Adaptive Shell (`src/shell/{mod,desktop,mobile,workspace}.rs`)**
   - Tracks `viewport_w` via `on_layout` and switches cleanly between `desktop::expanded_shell` and `mobile::compact_shell` using `ViewportClass::from_width(w, is_mobile).is_compact()`.
   - **Desktop (`desktop.rs`)**: Hidden `48px` title bar (`bento::shell::title_bar_shell`), `200px` left sidebar (`Library`, `Favorites`, `Settings`, locale switcher), system tray, window placement persistence, close-confirmation dialog, and `bind_frameless_reader_chrome`.
   - **Mobile (`mobile.rs`)**: Uses `bento::shell::{mobile_top_bar_with_below, mobile_touch_icon, floating_dock, floating_dock_item}` with `effective_safe_insets()` top/side/bottom R-corner margins, collapsible search bar, `44pt` circular top-bar touch icons (Rescan, Search, Language, About), and a 3-tab floating capsule dock (`Library`, `Favorites`, `Settings`) with live count badges and scroll auto-hide (`set_mobile_scroll_offset`).
   - **Hardware Back Stack (`handle_mobile_back`)**: `on_back_press` dismisses in strict priority order: mobile search bar → `active_action_sheet` → modal overlays / reader popovers → select mode → reader → detail → `Library` (returns `false` on root `Library`).
2. **Library & Favorites Grid (`src/views/library/{mod,cards}.rs`)**
   - Driven by `LayoutMetrics::current()`, `page_horizontal_padding()`, `bottom_scroll_clearance()`, and `ViewportClass` (3 balanced columns on phones, scaling up to 6 columns on wide desktops).
   - Desktop shows horizontally scrollable filter chips (`All`, `Comics`, `Novels`, `WantToRead`, `Completed`, `OnHold`, `Favorites`) and SVG-arrow sort chips (`Name` / `Status`), plus inline `BatchBar` in `Select` mode (without duplicating the header `Exit Select` or title-bar `Refresh`).
   - Mobile/compact removes the duplicate inline filter strip in favor of a compact `48dp` filter icon trigger (`icons::FILTER` with active indicator dot) opening a structured `bottom_sheet` (`Filter` section, `Sort Order` section with SVG arrows, and `Reset` button; dismissed by `Escape`/Android Back).
   - Mobile `BatchBar` anchors to the bottom thumb zone (hiding the floating dock during selection) with real `48dp` touch buttons and an `action_sheet` for **Set Status**.
   - Series cards scale cover height proportionally to card width (`card_w * 1.32`), add a minimal bottom-left corner badge (`icons::BOOK_OPEN` for Novel / `icons::IMAGE` for Manga), hide redundant green `Completed` footer badges for breathing room, and hide card corner `⋯` buttons during selection mode.
   - Continue Reading banner removes the redundant title prefix, truncates safely, and uses a `48dp` CTA on mobile.
3. **Series Detail (`src/views/detail/{mod,hero,chapters,edit_form}.rs`)**
   - Minimal single-row toolbar: mobile `[←] ... [★][⋯]` (`48dp` touch targets) opening a thumb-zone `bottom_sheet` for **Edit Info / Change Cover / Reading Status**; desktop `[← Back] ... [★ Favorite][⋯]` collapsing Edit Info, Change Cover, Open Folder, and Reading Status checkmarks into `styled_menu`.
   - Hero title sits outside `flex_wrap()` for reliable single-line truncation, hides `ReadingStatus::None` badges and empty metadata chips (`—`), shows a concise `Continue Reading` button with a truncated chapter/progress subtitle, and offers a primary `Start Reading` CTA when no progress exists yet.
   - Manga chapter cards highlight the currently reading chapter with safe truncation; novel chapter numbers use adaptive `min_w(28pt)` so 4-digit numbers never clip.
4. **Settings & Cross-Platform Storage (`src/views/settings/{mod,reader,appearance,keymap}.rs`, `src/paths.rs`)**
   - `src/paths.rs` resolves `data_dir()`, `default_db_path()`, `default_library_dir()`, and `saved_pages_dir()` cleanly for Desktop and Android (`HOME` / `/data/data/com.xcmm.mango/files`).
   - Library directory card removes the duplicate scan button, collapses manual directory path input behind a toggle disclosure (`SettingsManualDirToggle`), and requires confirmation via `bento::ui::confirm_dialog` (with `48dp` destructive buttons on mobile) before removing a directory.
   - Appearance card uses a non-repeating `Appearance & Language` heading and hides the mobile-only haptics toggle on desktop.
   - Desktop keymap groups all 8 rows under 3 scope subheadings (`Global`, `Workspace`, `Reader`) instead of repeating scope badges on every row.
5. **Immersive Reader (`src/views/{reader,novel_reader}.rs`, `src/store/{reader,novel,state}.rs`)**
   - Uses `StatusBarSetting::default().hidden(true).foreground(StatusBarStyle::Light)` on a hidden `nsh_base::nav_page()` during immersive reading (`Route::Reader` | `Route::NovelReader`).
   - Always renders with dark `reader-canvas` / `reader-overlay` tokens (or selected novel preset), supports Scroll / PageFlip / Single / Double / RTL, Fit modes, zoom/pan, Page Jump popover, and Mochi bottom status bar via `mochi::manga_reader_screen_with_hooks` and `mochi::novel_reader_screen_with_hooks`.
   - `ReaderImageHooks` wires `ChapterRequestGate` epoch cancellation on chapter switch, visible-first priority queue (`READER_VISIBLE_PATHS`), `Lifecycle::Background` prefetch pause & image cache trim (`ImageLruCache::with_decoded_budget(96, 64 MiB, 256 MiB)` -> `trim_fraction(1, 3)`), and foreground resume.
   - Saving a comic page uses `SaveDialog` on desktop and `mochi::image_cache::save_page_bytes_to_dirs` (targeting `/storage/emulated/0/Pictures/Mango`, `/sdcard/Pictures/Mango`, `dirs::picture_dir()/Mango`, and `paths::saved_pages_dir()`) on mobile.
6. **Modals & Overlays (`src/dialogs/mod.rs`)**
   - **Quick Edit** (single-column `bottom_sheet` on mobile for soft-keyboard safety; scrollable `500pt` modal on desktop), **Cover Picker** (responsive `bottom_sheet` on mobile / `580pt` modal on desktop, single header close control), **Directory Removal Confirmation** (`confirm_dialog` with warning icon and destructive confirmation, `48dp` mobile buttons), **About & Update Dialog**, **Mobile Action Sheet** (`bento::ui::action_sheet`), and **Mobile-Aware Notice Toast** (`bento::shell::mobile_aware_notice_overlay`).

---

## 4. Motion 2.0 Contract & Per-Screen Motion Inventory

### Motion 2.0 Semantic Presets (`BENTO_2_MOTION_PLAN.md` §03)
- Zero legacy `MOTION_*` constants and zero mount-time `reduce_motion()` snapshots remain in `src/`. All animations and transitions resolve reactively via `bento::motion` (`effective_duration_for`, `effective_timing_for`, `is_reduced_motion()`, `shared_element_transition`, `MotionToken`):
  - `I` (`0ms`): focus ring, disabled/selected state, drag tracking, instant fallback
  - `P` (`80ms` press / `120ms` settle): button/chip press tint & `0.98` scale on standalone buttons only (excluded on rows, inputs, window caption buttons)
  - `H` (`120ms` ease-out): pointer-only hover wash & border tint (no sticky hover on touch)
  - `G` (`150ms`): in-slot icon/text cross-fade (favorite star, status badge, busy glyph)
  - `S` (`180ms` ease-in-out): single active indicator / segmented / switch / nav highlight
  - `O` (`200ms` in / `140ms` out): popover, context menu, action sheet, modal dialog, notice toast
  - `L` (`220ms`): next local layout change (BatchBar, inline edit form, collapsible mobile search; never wraps virtual `list()` scroll or window resize)
  - `N` (`260ms`): route push/pop fade + `<=8pt` shift (never stacked with `X`)
  - `X` (`300ms`): shared-element cover transition (Library/Favorites SeriesCard cover -> Detail hero cover) keyed by stable series ID + view scope; falls back to `N` or `I` when source is offscreen, ID duplicates, cover fails to load, or back interrupts
  - `D` (`<=300ms`): velocity-damped settle / snap (no drag-reorder lists in Mango currently)
  - `B` (`~1s` cycle): spinner/busy indicator (`is_scanning`, reader decode), stops immediately when offscreen, unfocused, finished, or unmounted
- **Reduced Motion & Interruption**: `reduce_motion()` collapses translations, scales, and loops to instant state swaps (`I`) with explicit static state/text. Rapid state flips use last-target-wins redirection from the current visual value; business state commits before visual transitions.

### Motion Inventory (All Screens, Overlays & §06 Scenarios)

| Surface / Screen | State Change & Trigger | Preset & Mechanism | Reduced Motion & Interruption | Keyboard / Back Path | Verified |
|---|---|---|---|---|---|
| **Desktop Shell (`shell/desktop.rs`)** | Theme mode (`System`/`Light`/`Dark`), title-bar scanning badge, close-confirm dialog | `S` on theme segmented; `G`/`O` on scanning badge & `confirm_close_dialog` | `I` instant swap; closing `confirm_close_dialog` restores focus & cancels without quitting | `Esc` closes `confirm_close_dialog`; `mod+,` -> Settings; `mod+r` -> Rescan (`When::Auto` / modal-isolated) | `shell_sidebar_locale_switch_theme_and_about_dialog`, `desktop_keymap_ime_safety_modal_isolation_reader_actions_and_settings_rebind` |
| **Desktop Sidebar (`shell/desktop.rs`)** | Active route switch (`Library` / `Favorites` / `Settings`), count badge, locale button press | `S` (`sidebar_nav_item_reactive`), `P`/`H` (`locale_pill_button` in `ui/mod.rs`) | `I` instant fill/label swap; rapid tab switching redirects to latest route | Tab + Enter/Space; route state persists across resize | `shell_sidebar_locale_switch_theme_and_about_dialog`, `bulk_batch_bar_and_runtime_reduce_motion_toggle` |
| **Mobile Top Bar (`shell/mobile.rs`)** | Collapsible search bar open/close, `<=2` right touch icons (`Refresh`, `Search`) | `L`/`O` on search row mount; `P`/`H` (`scale(0.95)`) on 44pt touch icons | `I` instant show/hide & tint; tapping search while on Settings switches to Library | Android Back closes search bar first (`handle_mobile_back`) | `android_compact_shell_top_bar_dock_settings_and_manual_dir`, `android_action_sheet_detail_and_hardware_back_stack` |
| **Mobile Floating Dock (`shell/mobile.rs`)** | Scroll auto-hide (`set_mobile_scroll_offset`), tab switch (`Library`/`Favorites`/`Settings`) | `floating_dock` `translate_y(0 <-> 112pt)` + opacity; `S` on active dock pill | `I` (`0ms`) dock show/hide; detail overlay hides dock cleanly | Dock tab switches primary tab & resets scroll clearance | `android_compact_shell_top_bar_dock_settings_and_manual_dir`, `android_action_sheet_detail_and_hardware_back_stack` |
| **Library & Favorites (`views/library/{mod,cards}.rs`)** | Desktop fading filter chips & SVG-arrow sort chips, mobile `48dp` filter icon trigger + structured `bottom_sheet`, proportional cover grid (`card_w * 1.32`) with media-kind corner badge, inline desktop / bottom-anchored mobile `BatchBar`, SeriesCard hover/fav/context menu | `H`/`S` on chips/sort; `O` on filter `bottom_sheet`; `L`+`O` on `BatchBar`; `140ms` `Swap` cover fade-in; **zero row enter animation** on `list()` | `I` instant swaps; zero row-recycle state bleed (`at.index()`, zero per-row signals) | `mod+f` focuses search (`When::Auto`); `Esc`/Back exits `select_mode` or dismisses `bottom_sheet` | `library_scan_search_filter_favorite_batch_and_detail_persistence`, `mobile_cols_filter_sheet_settings_about_and_detail_brief_collapse` |
| **Library §06: Bulk Batch Bar & Virtual Grid** | Entering/exiting `Select` mode & bulk favorite/status update over virtualized grid | `L` on `BatchBar` appearance; `I`/`G` in-place badge update without full-grid bounce | Always instant row update; preserves scroll offset & business IDs; reacts to runtime `reduce_motion` | `Esc` exits `Select` mode; Android Back exits `Select` mode | `bulk_batch_bar_and_runtime_reduce_motion_toggle`, `library_scan_search_filter_favorite_batch_and_detail_persistence` |
| **Series Detail (`shell/workspace.rs`, `views/detail/{mod,hero,chapters,edit_form}.rs`)** | Native `nav_stack()` + `nav_page().header_visible(false)` (`ScreenAnimation::Shared` / `Slide` / `None`), single-row toolbar (`⋯` `styled_menu` desktop / `bottom_sheet` mobile), collapsible 3-line summary (`Layout`), `inline_edit_form`, active-chapter highlight | `X` (`300ms` via `shared_screen_animation()`) or `N` (`260ms`); `O` on detail `bottom_sheet`/`styled_menu`; `L` on `inline_edit_form` & `detail-brief-toggle` | `I` instant swap; **§06 fallback**: offscreen source, duplicate ID, failed decode, non-grid trigger, or back-interrupt falls back to `N`/`I` | `Esc` / Android Back (`Alt+Left`) / desktop `bind_aux_navigation` pops sheet -> Detail -> previous tab | `shared_element_x_bidirectional_and_n_i_fallbacks`, `mobile_cols_filter_sheet_settings_about_and_detail_brief_collapse`, `novel_detail_renders_chapter_list_and_char_counts` |
| **Settings (`views/settings/{mod,reader,appearance,keymap}.rs`)** | `page_scroll_body_adaptive`, `motion_preference_picker`, inline `about_panel_with_tagline`, scope-grouped `shortcut_recorder_button` (`mango.keymap.v1`), collapsible manual dir input & directory removal confirmation | `S` on segmented/toggle/accent/motion picker; `L` on manual dir disclosure; `H`/`P` on keycap recorder | `I` instant token/control swap; `motion_preference_picker` updates runtime motion globally | Full keyboard Tab/Enter/Space; `Esc` cancels keycap recording or remove-dir dialog cleanly | `settings_accent_color_and_reader_status_bar_persist`, `removing_root_dir_in_settings_removes_series_from_library`, `desktop_keymap_ime_safety_modal_isolation_reader_actions_and_settings_rebind`, `mobile_cols_filter_sheet_settings_about_and_detail_brief_collapse` |
| **Modals (`dialogs/mod.rs`)** | Quick Edit (`bottom_sheet` mobile / scrollable `500pt` modal desktop), Cover Picker (`bottom_sheet` mobile / `580pt` modal desktop), Directory Remove `confirm_dialog`, About & Updates (`about_dialog_with_tagline`) | `modal_dialog`/`bottom_sheet` `O` (`scrim` fade + rise); `P`/`H` on candidate cover tiles (`cover_candidate_tile`) | `I` instant appear/dismiss; closing cancels pending edit draft & returns focus | `Esc` / backdrop click / Android Back closes top modal only; keymap dispatch suppressed while open | `shell_sidebar_locale_switch_theme_and_about_dialog`, `removing_root_dir_in_settings_removes_series_from_library`, `desktop_keymap_ime_safety_modal_isolation_reader_actions_and_settings_rebind`, `library_scan_search_filter_favorite_batch_and_detail_persistence` |
| **Mobile Action Sheet (`shell/mod.rs`, `library/cards.rs`)** | Bottom sheet open from 44pt card button, row press, scrim/Cancel/Back dismiss | `action_sheet` `O` (`FadeInUp` card + scrim fade); `H`/`P` on 48pt rows | `I` instant appear/dismiss; `dialog().on_cancel` prevents underlying pointer leaks | Android Back (`app.back()`) / `Esc` closes `dialog()` before underlying views | `android_action_sheet_detail_and_hardware_back_stack` |
| **Notice Toast (`shell/mod.rs`)** | Scan complete, save page, import, error notice appear/auto-dismiss | `mobile_aware_notice_overlay` `O` bottom-edge reveal clearing `floating_dock` & gesture bar | `I` instant appear/dismiss; non-focus-stealing | Does not steal focus; dismissed automatically or via action | `library_scan_search_filter_favorite_batch_and_detail_persistence`, `desktop_keymap_ime_safety_modal_isolation_reader_actions_and_settings_rebind` |
| **Immersive Comic Reader (`views/reader.rs` -> `mochi`)** | HUD top/bottom + custom window controls show/hide, Page Jump / Chapter Picker / Quick Settings popovers, zoom/pan, Scroll/PageFlip, `ReaderImageHooks` cancel & bg trim | Delegated to `mochi::manga_reader_screen_with_hooks`: `O` on HUD/popovers, `I` 1:1 drag pan, `P`/`H` on HUD/window controls | `I` instant HUD/popover/zoom swap; `B` spinner stops when decoded or closed; `Lifecycle::Background` pauses prefetch & trims cache | `n`/`p`/`h`/`Arrow*`/`Space`/`0`/`-`/`=`/`Alt+Enter` (`When::Auto`); Page Jump `Enter` submits, `Esc` cancels input/popover without exiting Reader; `Esc`/Back exits Reader | `mochi_reader_image_hooks_chapter_cancel_priority_and_background_trim`, `desktop_keymap_ime_safety_modal_isolation_reader_actions_and_settings_rebind`, `reader_modes_rtl_navigation_progress_save_and_continue_reading_banner`, `reader_page_jump_scroll_pageflip_double_clamp_and_cancel`, `reader_stays_dark_when_outer_theme_is_light`, `reader_window_controls_hide_with_hud_and_localize` |
| **Immersive Novel Reader (`views/novel_reader.rs` -> `mochi`)** | Page flip (`Slide` / `Cover` + spine shadow / `Fade` / Scroll), Chapter Picker, typography/theme popovers, EPUB lightbox, `ReaderImageHooks` gating | Delegated to `mochi::novel_reader_screen_with_hooks`: `AnimatedValue` (`240/260/200ms`), `O` on popovers/lightbox | `I` instant page swap & lightbox; HUD fades without shifting body text; `Lifecycle::Background` pauses & trims | `Arrow*`/`Space`/`Esc` & Android Back follow Mochi reader contract | `novel_detail_renders_chapter_list_and_char_counts`, `novel_reader_prev_chapter_at_end_loads_previous_chapter` |

---

## 5. Accessibility & Keyboard Contract

- Every interactive control uses semantic `bento::ui` wrappers built on `nsh_base` (`button()`, `input()`, `checkbox()`, `switch()`, `menu()`, `popover()`).
- Every icon-only button (`Refresh`, `Select`, `Back`, `Edit`, `Favorite`, `Prev/Next Chapter`, `Quick Settings`, `Fullscreen`, `Minimize`, `Maximize/Restore`, `Close Window`, `Close Dialog`, `Clear Search`, `Zoom In/Out/Reset`, `Jump to Page Confirm`) and the clickable center page indicator (`Jump to page`) carries an explicit `accessibility_label`.
- Status is never conveyed by color alone: reading statuses (`WantToRead` / `Completed` / `OnHold`) pair semantic color with localized text labels in filters, badges, and detail controls.
- **Desktop Keymap (`bento::keymap`, `src/store/keymap.rs`, `mango.keymap.v1`)**:
  - Uses `bento::keymap::bind_desktop_keymap` with `When::Auto` IME safety (`composing()` protection), modal isolation (blocked while `about_open`, `quick_edit_open`, `cover_picker_open`, or keymap recording is active), and reserved OS shortcut blocking (**NO `F11`**, rejecting `f11` in Settings validation).
  - Global / Workspace defaults:
    - `app.settings`: `mod+,` (open Settings)
    - `search.focus`: `mod+f` (switch to Library & focus search input via `search_focus_seq`)
    - `app.refresh`: `mod+r` (rescan comic library outside Reader)
    - `navigation.back`: `alt+left` (pop Reader -> Detail -> collection)
    - `window.fullscreen`: `alt+enter` (toggle desktop fullscreen — never `F11`)
  - Scoped Reader defaults (`Route::Reader` | `Route::NovelReader`):
    - `reader.next_page`: `n`
    - `reader.previous_page`: `p`
    - `reader.toggle_hud`: `h`
  - **Settings Keymap Card (`views/settings.rs`)**: supports inline rebind, reserved `F11` error banner, conflict detection + `Replace Conflict`, per-row reset, `Reset All Defaults`, and `Escape` recording cancellation before modal/route dismissal.
- **Direct `Escape` & Reader Keys (`on_key`)**:
  - `escape`: Cancel active keymap recording -> close topmost popover/context menu/modal dialog (including Page Jump popover via `When::Always`), exit `select_mode`, pop `Detail` back to collection, or exit Reader back to Detail/Library.
  - **In Reader (handled inside `mochi`)**:
    - Single-key reader shortcuts (`Arrow*`, `Space`, `0`, `-`, `=`) use `When::Auto` so typing digits in the Page Jump input never triggers reader navigation or zoom.
    - `Enter` inside the Page Jump input submits and jumps to the clamped `1..=total` page; `Escape` cancels the popover cleanly without leaving fullscreen or exiting Reader.
    - `ArrowLeft` / `ArrowUp`: Previous page (or Next page in RTL PageFlip) / Scroll up
    - `ArrowRight` / `ArrowDown` / `Space`: Next page (or Previous page in RTL PageFlip) / Scroll down
    - `+` / `=`: Zoom in (+25%); `-`: Zoom out (-25%); `0`: Reset zoom & pan (`1.0x`, `0, 0`)

---

## 6. M2 Component Ledger & Local/NSH UI Audit

Disposition tags: `reuse` (consume Bento/Mochi/NSH semantic primitive directly), `migrate` (custom local widget or direct `nsh_base` call to align with Bento 2.0 tokens/presets in M4), `keep` (intentional brand/platform behavior preserved), `n/a` (non-painted OS/dialog integration).

| 组件 ID | 导出名 / 本地符号 | 使用页 | 变体 | 状态 | 负责人 | 证据 | 结论 |
|---|---|---|---|---|---|---|---|
| A01 | `bento::ui::{action, action_sm, action_with_icon, action_busy}` | Library, Favorites, Detail, Settings, Dialogs | Primary / Secondary / Ghost / Busy | Rest / Hover / Pressed / Disabled / Busy / Focus | Mango | `views/{library,detail,settings}`, `dialogs/mod.rs` | `reuse` |
| A02 | `bento::ui::{icon_action_with_tip, icon_action_spinning_with_tip}` | Title Bar, Library, Detail, Settings, Dialogs | Secondary / Subtle / Danger / Spinning | Rest / Hover / Pressed / Busy / Focus | Mango | `shell/desktop.rs`, `library/mod.rs`, `detail/mod.rs`, `settings.rs`, `dialogs/mod.rs` | `reuse` |
| A05 | `bento::ui::{segmented_text_group, segmented_text_item}` | Library, Favorites, Settings | Text segmented | Rest / Hover / Selected / Focus | Mango | `library/mod.rs`, `settings.rs` | `reuse` |
| B01 | `bento::ui::{text_field_reactive, textarea_reactive}` | Detail, Settings, Dialogs | Single-line / Multiline | Rest / Hover / Focus / Editing | Mango | `dialogs/mod.rs`, `detail/edit_form.rs`, `settings.rs` | `reuse` |
| B02 | `bento::ui::search_input_reactive` | Library, Mobile Top Bar | Reactive search + clear | Empty / Typing / Focus | Mango | `library/mod.rs`, `shell/mobile.rs` | `reuse` |
| B03 | `bento::ui::tag_input` | Quick Edit, Detail Edit | Tag chips + input | Rest / Add / Remove / Focus | Mango | `dialogs/mod.rs`, `detail/edit_form.rs` | `reuse` |
| B06 | `bento::ui::toggle_switch_reactive` | Settings | Reactive switch | Off / On / Hover / Focus | Mango | `settings.rs` | `reuse` |
| D01/D02 | `bento::ui::{styled_menu, styled_context_menu, styled_menu_item, styled_menu_item_checked, styled_menu_separator}` | Library, Favorites | Dropdown menu / Context menu | Closed / Open / Hover / Checked | Mango | `library/mod.rs`, `library/cards.rs` | `reuse` |
| E01 | `bento::ui::sidebar_nav_item_reactive` | Desktop Sidebar | Icon + Label + Count | Rest / Hover / Selected / Focus | Mango | `shell/desktop.rs` | `reuse` |
| E02 | `bento::shell::{floating_dock, floating_dock_item}` | Mobile Bottom Dock | 3-tab dock + badge | Visible / Auto-hidden / Selected | Mango | `shell/mobile.rs` | `reuse` |
| E03 | `bento::ui::filter_chip` | Library, Favorites, Detail | Filter / Status pill | Rest / Hover / Selected / Focus | Mango | `library/mod.rs`, `detail/mod.rs` | `reuse` |
| G01 | `bento::ui::{setting_row, section_title_with_icon}` | Settings | Desktop row / Section header | Static / Interactive | Mango | `settings.rs` | `reuse` |
| G02 | `bento::ui::accent_color_picker` | Settings | Preset + Custom swatch | Rest / Selected / Focus | Mango | `settings.rs` | `reuse` |
| H01 | `bento::ui::{action_sheet, ActionSheetItem, ActionSheetTone}` | Mobile Card Actions | Normal / Primary / Destructive | Open / Dismiss / Row Hover | Mango | `shell/mod.rs`, `library/cards.rs` | `reuse` |
| I01 | `bento::ui::card` | Detail Edit, Settings | Static surface container | Rest | Mango | `detail/edit_form.rs`, `settings.rs` | `reuse` |
| I02 | `bento::ui::form_field` | Quick Edit, Detail Edit | Label + Control | Rest | Mango | `dialogs/mod.rs`, `detail/edit_form.rs` | `reuse` |
| I03 | `bento::ui::divider` | Settings | Hairline divider | Static | Mango | `settings.rs` | `reuse` |
| I04 | `bento::ui::status_badge` (`ui::status_badge_for`, `status_badge_reactive`) | Title Bar, Mobile Bar, Library, Detail | Ok / Warn / Info / Neutral | Static / Reactive | Mango | `ui/mod.rs`, `shell/*`, `library/*`, `detail/*` | `reuse` |
| I05 | `bento::ui::empty_state` | Library, Favorites, Detail, Cover Picker | Title + Desc | Static | Mango | `library/mod.rs`, `detail/mod.rs`, `dialogs/mod.rs` | `reuse` |
| I07 | `bento::ui::modal_dialog`, `bento::updater::about_dialog_with_tagline`, `bento::shell::confirm_close_dialog` | Root Shell, Dialogs | Quick Edit / Cover Picker / About / Close Confirm | Open / Dismiss / Focus | Mango | `dialogs/mod.rs`, `shell/mod.rs` | `reuse` |
| I09 | `bento::shell::mobile_aware_notice_overlay` | Root Shell | Bottom-edge toast | Open / Auto-dismiss | Mango | `shell/mod.rs` | `reuse` |
| J01 | `bento::ui::icons::*`, `ui::icons::{brand_mark, tray_icon_src}` | Global, Tray | 16/18/20/24px SVG + Brand/Tray | Static | Mango | `ui/icons.rs` | `reuse` / `keep` |
| K01 | `bento::shell::{desktop_window, title_bar_shell, title_bar_brand_clickable, title_bar_right_with_theme, about_icon_button, mobile_top_bar_with_below, mobile_touch_icon, remember_window_placement, bind_close_handler}` | Root, Desktop & Mobile Shells | Window / Title Bar / Mobile Bar | Active / Resize / Fullscreen | Mango | `lib.rs`, `shell/{desktop,mobile}.rs` | `reuse` |
| K03 | `nsh_core::prelude::list` (`series_virtual_grid`, `novel_chapters_list`, `comic_chapters_grid`) | Library, Favorites, Detail | Virtualized grid / 1-2 col list | Scroll / Recycle (zero row signals) | Mango | `library/cards.rs`, `detail/chapters.rs` | `reuse` |
| L01 | `ui::cover_image` | Library, Banner, Detail Hero, Cover Picker, Chapters | Async cover + placeholder + `on_load`/`on_error` | Loading / Fade-in (`Swap` reactive) / Failed -> `N` | Mango | `ui/mod.rs` | `migrated` (`reuse` wrapper) |
| L02 | `views::library::cards::series_virtual_grid` Card & `ui::series_card_*` | Library, Favorites | Desktop context-menu / Compact 44pt sheet trigger | Rest / Hover / Selected / Favorited / Focus / `X` | Mango | `ui/mod.rs`, `views/library/cards.rs` | `migrated` |
| L03 | `views::library::mod::{continue_reading_banner, batch_bar}` + `ui::batch_menu_trigger` | Library, Favorites | Continue card / Conditional BatchBar (`L`+`O`) | Hidden / Shown / Hover / Focus | Mango | `ui/mod.rs`, `views/library/mod.rs` | `migrated` |
| L04 | `views::detail::hero::{hero_section, cover_card, metadata_column, meta_chip}` | Detail | Compact stacked / Expanded row + edit scrim (`ui::cover_edit_scrim_button`) | View / Edit-scrim Hover / Active / `X` Target | Mango | `ui/mod.rs`, `views/detail/hero.rs` | `migrated` |
| L05 | `views::detail::mod::detail_toolbar` + `ui::detail_favorite_button` & `edit_form::inline_edit_form` | Detail | Safe-area toolbar / Semantic Favorite pill / `L` 1-2 col form | Rest / Hover / Favorited / Expanded | Mango | `ui/mod.rs`, `views/detail/{mod,edit_form}.rs` | `migrated` |
| L06 | `views::detail::chapters::{comic_chapters_grid, novel_chapters_list}` + `ui::{comic_chapter_card, novel_chapter_row}` | Detail | Comic card grid / Novel row + current badge | Rest / Hover / Current / Pressed / Focus | Mango | `ui/mod.rs`, `views/detail/chapters.rs` | `migrated` |
| L07 | `views::settings::{responsive_setting_row, library_directories_card, desktop_keymap_card}` | Settings | Mobile-stacked row / Desktop inline row / Keymap rebind | Rest / Recording / Conflict / Mobile touch (`44pt`) | Mango | `views/settings.rs` | `migrated` |
| L08 | `ui::cover_candidate_tile` | Cover Picker | Thumbnail tile (`112x156`) | Rest / Hover / Pressed / Focus | Mango | `ui/mod.rs`, `dialogs/mod.rs` | `migrated` |
| L09 | `ui::locale_pill_button` | Desktop Sidebar | Full-width pill (`34pt`) | Rest / Hover / Pressed / Focus | Mango | `ui/mod.rs`, `shell/desktop.rs` | `migrated` |
| M01 | `mochi::manga_reader_screen_with_hooks` + `mochi::hud::bind_frameless_reader_chrome` | Comic Reader | Scroll / PageFlip / Single / Double / RTL + `ReaderImageHooks` | HUD / Popovers / Zoom / Bg Trim | Mochi/Mango | `views/reader.rs`, `store/reader.rs`, `shell/desktop.rs` | `reuse` |
| M02 | `mochi::novel_reader_screen_with_hooks` | Novel Reader | Slide / Cover / Fade / Scroll, 1-2 cols + `ReaderImageHooks` | HUD / Popovers / Lightbox / Bg Trim | Mochi/Mango | `views/novel_reader.rs`, `store/reader.rs` | `reuse` |
| N01 | `nsh_base::{theme, tokens_of}` | Global, Settings | Semantic `Theme` tokens | Light / Dark / Accent | Mango | `lib.rs`, `settings.rs`, all views | `reuse` |
| N02 | `nsh_base::nav_page().hidden().status_bar(...)` | Immersive Reader | Hidden status bar | Reader Active | Mango | `shell/mod.rs` | `keep` |
| N03 | `nsh_base::button` (isolated strictly inside `src/ui/mod.rs` semantic wrappers) | Library Cards, Detail, Cover Picker, Sidebar | Centralized Bento 2.0 button roles | Hover / Pressed / Focus (`focus_ring`) | Mango | `ui/mod.rs` (zero direct `base_button` outside `ui/`) | `migrated` |
| N04 | `bento::keymap::bind_desktop_keymap` (`When::Auto`) + `on_key_with` (`Escape`) & `on_back_press` | Root Shell, Desktop Shell | `mango.keymap.v1` + `escape` + Android Back | IME-Safe / Modal-Isolated / Recording-Safe | Bento/Mango | `store/keymap.rs`, `shell/{mod,desktop}.rs` | `migrated` |
| N05 | `nsh_core::file_dialog::{OpenDialog, FileFilter, pick_paths}` & `nsh_core::element::desktop::{tray, set_tray, MenuItem, quit}` | Dialogs, Settings, Desktop Tray | OS file/folder picker & Native system tray | Non-painted OS host | Mango | `dialogs/mod.rs`, `settings.rs`, `shell/desktop.rs` | `n/a` |

---

## 7. §06 Shared Element (`X`) Verification & Rollout Notes for `Matcha`

`Mango` validates NSH `0.12.0` `View::shared_element` + `bento::motion::shared_element_transition` end-to-end across Desktop (`Windows` tested) and fallback paths in `tests/screen.rs::shared_element_x_bidirectional_and_n_i_fallbacks`:

1. **Scope-Qualified Keys Prevent Multi-Tab Collisions**:
   - Cover keys use `mango:cover:<scope>:<series_path>` (`scope` = `"library"` | `"favorites"`).
   - Never share bare IDs across independent tabs/pages: if Library and Favorites keep or overlap mounts, unscoped keys cause cross-tab geometry hijacking.
2. **Keep the Source Collection Mounted Under Detail**:
   - Render `Detail` conditionally inside the same workspace `Box` while keeping the Library/Favorites collection mounted underneath (switching interactive focus / hiding lifted source cover via `when(|| !is_lifted(), ...)`).
   - Unmounting the grid when pushing `Detail` destroys both `list()` scroll position and the return `X` geometry target.
3. **Avoid Outer Clip Distortion & Track Image Readiness**:
   - Place `.shared_element(key).shared_transition(shared_element_transition)` inside the card cover wrapper, using concentric radii (`concentric_radius(theme().radius.0 * 1.5, 1.0)`), without clamping parent clip wrappers asymmetrically during flight.
   - Track `on_load` / `on_error` (`clear_image_failed` / `mark_image_failed`) so missing or failed covers skip `X` and cleanly run `N`.
4. **Mandatory Guardrails & Clean `N` / `I` Fallback Matrix (Reuse Pattern for `Matcha`)**:
   - **Runtime `reduce_motion()` -> `I`**: Checked dynamically in `card_shared_element_key`, `detail_shared_element_key`, and `detail_transition_kind` (`0ms` instant swap; never snapshot `reduce_motion()` at mount).
   - **Duplicate IDs -> `N`**: If the active filtered collection contains `> 1` matching item for the target key, return `None` for `.shared_element(...)` and route via `N`.
   - **Offscreen Source -> `N`**: Record virtual-grid scroll/viewport bounds via `on_scroll` + `on_layout` (`set_grid_viewport_metrics` / `is_grid_card_visible`); if the clicked card or return target is outside the viewport, fall back to `N`.
   - **Non-Grid Triggers -> `N`**: Opening Detail from Continue Reading banner, reader Back (`go_back_from_reader`), or switching origin scope disables `X` on enter/return and uses `N`.
   - **Mid-Flight Back Interrupt -> `N`**: Track an active flight generation (`310ms` timeout matching `DEFAULT_SHARED_TRANSITION` `300ms`). If Back / `Escape` triggers while `in_flight`, suppress the return `shared_element` key immediately (`suppress_return_shared = true`) and settle cleanly via `N` with zero ghost layers.

---

## 8. NSH 0.12.0 Upgrade Notes (`v1.9.0`)

- **Baseline**: `NSH 0.12.0 · Bento v2.4.0 · Mochi v2.4.0 · Mango v1.9.0`.
- **Novel Reader Keyboard Flip (`ISSUE-017`)**: `views/novel_reader.rs` wires `NovelReaderHost::on_bind_flip` to `store::set_novel_flip_handler`, so desktop `READER_NEXT_PAGE` / `READER_PREVIOUS_PAGE` shortcuts invoke the animated flip handler in `Route::NovelReader`.
- **Windows Installer Defaults (`ISSUE-018` / `ISSUE-019`)**: `.github/workflows/release.yml` calls `reusable-release-windows.yml@v2.4.0` with `create-desktop-shortcut: false` (`Flags: unchecked` on `desktopicon`) and `runasoriginaluser` post-install launches.
