# Mango Design Document

## 1. Product Purpose & Targets

**Mango** (`nsh-app-mango`) is a lightweight, high-performance native dual-platform (Desktop & Android) local manga & novel reader built on **Native Shell (NSH 0.8.0)**, **`Bento` (`v1.12.0`)**, and **`Mochi` (`v1.3.1`)**.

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
| [logo-mark] Mango [v1.5.0]    [Route Title] [Scanning]   [Refresh][About][S/L/D] | 48px Title Bar
+--------------------+---------------------------------------------------------+
| Sidebar (200px)    | Active Workspace View (flex_1)                          |
|  - Library         |   - Library / Favorites: Continue Reading banner,       |
|  - Favorites       |     Filter pills, Sort controls, Batch bar (in Select), |
|  - Settings        |     virtual_list responsive SeriesCard grid             |
|                    |   - Detail: Toolbar (Back/Edit/Status/Star), Hero Cover |
|  ---               |     & Metadata, Continue Reading CTA, Inline Edit form, |
|  [Locale Toggle]   |     virtual_list Chapter grid                         |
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
   - Scrollable filter chips (`All`, `Comics`, `Novels`, `WantToRead`, `Completed`, `OnHold`, `Favorites`) and sort toggle (`Name` / `Status`), plus `BatchBar` when `Select` mode is active.
   - Desktop cards use right-click `styled_context_menu`; mobile/compact cards expose a `44x44pt` touch action button opening `bento::ui::action_sheet` (View Details, Favorite/Unfavorite, Quick Edit, Cover Picker, Mark Read/Unread) and hide desktop-only `reveal_in_file_manager`.
3. **Series Detail (`src/views/detail/{mod,hero,chapters,edit_form}.rs`)**
   - Safe-area top toolbar (`effective_safe_insets().top + 4.0` on mobile), `44pt` touch targets, horizontally scrollable status chips on compact widths, and desktop-only `reveal_in_file_manager` hidden on mobile.
   - Stacks cover above metadata on narrow/mobile widths (`ViewportClass::is_compact()`), stacks inline edit form rows vertically, and adapts comic chapter grid (2–4 cols) and novel chapter list (1–2 cols, `48pt` rows on mobile) with `bottom_scroll_clearance()`.
4. **Settings & Cross-Platform Storage (`src/views/settings.rs`, `src/paths.rs`)**
   - `src/paths.rs` resolves `data_dir()`, `default_db_path()`, `default_library_dir()`, and `saved_pages_dir()` cleanly for Desktop and Android (`HOME` / `/data/data/com.xcmm.mango/files`).
   - Library section adds **Import Files...** (`OpenDialog::files()` for `.cbz`/`.zip`/`.epub`/`.txt`, safely copied in background `blocking` task with `bento::sanitize_filename_segment` & collision suffixes into `default_library_dir()` and auto-scanned) and **Manual Directory Input** alongside folder picker, while hiding desktop-only `open_directory` on mobile.
5. **Immersive Reader (`src/views/{reader,novel_reader}.rs`, `src/store/reader.rs`)**
   - Uses `StatusBarSetting::default().hidden(true).foreground(StatusBarStyle::Light)` on a hidden `screen()` during immersive reading (`Route::Reader` | `Route::NovelReader`).
   - Always renders with dark `reader-canvas` / `reader-overlay` tokens (or selected novel preset), supports Scroll / PageFlip / Single / Double / RTL, Fit modes, zoom/pan, Page Jump popover, and `Mochi v1.3.1` bottom status bar.
   - Saving a comic page uses `SaveDialog` on desktop and `mochi::image_cache::save_page_bytes_to_dirs` (targeting `/storage/emulated/0/Pictures/Mango`, `/sdcard/Pictures/Mango`, `dirs::picture_dir()/Mango`, and `paths::saved_pages_dir()`) on mobile.
6. **Modals & Overlays (`src/dialogs/mod.rs`)**
   - **Quick Edit Modal**, **Cover Picker Modal**, **About & Update Dialog**, **Mobile Action Sheet** (`bento::ui::action_sheet`), and **Mobile-Aware Notice Toast** (`bento::shell::mobile_aware_notice_overlay`).

---

## 4. Motion Tokens & Motion Inventory

### Motion Tokens (`bento::ui`)
- `instant`: `120ms` (`ease-out`) — hover background washes, border tints, tooltip fade
- `fast`: `150ms` (`cubic-bezier(0.22, 1, 0.36, 1)`) — button/chip press scale (`0.97`, icon buttons `0.95`)
- `base`: `240ms` (`ease-in-out`) — sidebar selection, segmented mode switch, reader HUD bar & page pill reveal
- `slow`: `360ms` (`ease-out`) — modal dialog entrance (rise `8pt` + opacity), popover scale-in from trigger
- **Reduced Motion**: `reduce_motion()` checked everywhere; scales, slides, and fades collapse to instant state swaps.

### Motion Inventory (All Screens)

| Surface / Screen | State Change | Tool & Tokens | Reduced Motion | Verified |
|---|---|---|---|---|
| **Global Controls (`bento::ui`)** | Button, segmented item & filter chip hover / press | Native `.hover()` wash (`instant`, ease-out) + `.active(\|s\| s.scale(0.97))` (`fast`, soft settle) | Hover wash instant; press scale disabled (`1.0`) | [ ] |
| **Global Controls (`bento::ui`)** | Icon-only button & reader HUD button press | Native `.hover()` wash (`instant`) + `.active(\|s\| s.scale(0.95))` (`fast`) | Instant tint change, no scale | [ ] |
| **Global Controls (`bento::ui`)** | Keyboard focus ring | Native `.focus_visible(bento::ui::focus_ring)` (`theme().ring`) outside border | Always visible | [ ] |
| **Title Bar (`shell.rs`)** | Theme mode (`System`/`Light`/`Dark`) & Locale switch | `bento::shell::theme_mode_segmented` / `segmented_text_item` (`base`, ease-in-out) | Instant swap | [ ] |
| **Settings (`settings.rs`)** | Dynamic accent color chip press & live token swap | `accent_chip` hover wash (`instant`) + `.active(\|s\| s.scale(0.97))` (`fast`) + `bento::theme_accent::apply_accent_theme` | Instant swap, no scale | [x] |
| **Sidebar (`shell.rs`)** | Active route change (`Library` / `Favorites` / `Settings`) | `bento::ui::sidebar_nav_item_reactive` selected fill & accent foreground transition (`base`) | Instant swap | [ ] |
| **Library / Favorites Grid** | SeriesCard hover, select-checkbox toggle & favorite star change | Card border/wash transition (`instant`); star color/glyph swap (`fast`); zero card scale/lift on virtualized rows | Instant swap | [ ] |
| **Library / Favorites Grid** | Virtual list row recycling, search & filter updates | Intentionally **no row enter animation** on search/scroll/recycle to keep 1,000+ series scrolling 0-jank | N/A (always instant) | [ ] |
| **Library Batch Bar** | Batch action bar appear / dismiss | Conditional mount with opacity + 4pt vertical settle (`base`) | Instant show/hide | [ ] |
| **Series Detail** | Inline edit panel expand / collapse & cover hover overlay | Conditional mount (`base`); cover camera overlay opacity (`instant`) | Instant show/hide | [ ] |
| **Immersive Reader** | HUD top bar (with top-right window controls), page pill & edge nav arrows show / hide | Opacity + subtle vertical slide (`base`, ease-in-out); window control hover wash (`fast`) + press scale `0.95` | Instant show/hide, no scale | [ ] |
| **Immersive Reader** | Center page indicator (`current / total`) press & Page Jump popover | Button hover wash (`instant`) + press scale `0.97` (`fast`); `styled_popover` origin-anchored scale (`0.96 -> 1.0`) & fade (`instant`) | Instant wash/show/hide, no scale | [ ] |
| **Immersive Reader** | Chapter Picker & Quick Settings popovers open / close | `bento::ui::styled_popover` origin-anchored scale (`0.96 -> 1.0`) & fade (`instant`) | Instant show/hide | [ ] |
| **Immersive Reader** | Zoom (`+`/`-`/Ctrl+Wheel) & drag pan | Direct 1:1 pointer tracking during drag (`pan_x`/`pan_y` set immediately); zoom step transition (`fast`) | Instant zoom step | [ ] |
| **Novel Reader (`novel_reader.rs`)** | Page flip (`Slide` / `Cover` with spine shadow / `Fade`) | Native compositor `AnimatedValue::timing` (`base` 240ms / 260ms Cover / 200ms Fade, ease-out) on `bind_translate_x` & `bind_opacity` | Instant page swap (`reduce_motion()`) | [x] |
| **Novel Reader (`novel_reader.rs`)** | Inline EPUB illustration lightbox & theme/typography popovers | `styled_popover` origin-anchored scale & fade (`instant`); full-window scrim lightbox | Instant show/hide | [x] |
| **Modals (`dialogs/`)** | Quick Edit, Cover Picker, About / Update dialogs | `bento::ui::modal_dialog` scrim fade + surface rise (`8pt`, `slow`, ease-out) | Instant appear/dismiss | [ ] |
| **Context Menu** | Right-click menu on SeriesCard | `bento::ui::styled_context_menu` anchored popup scale + fade (`fast`) | Instant appear/dismiss | [ ] |
| **Notice Toast** | Scan complete / error / saved toast | `bento::shell::mobile_aware_notice_overlay` bottom-edge reveal (`base`, ease-out) above floating dock on mobile | Instant appear/dismiss | [x] |
| **Mobile Top Bar (`mobile.rs`)** | Collapsible search bar & `mobile_touch_icon` press | Conditional search row mount; `44pt` touch icon tint (`fast`) + `scale(0.95)` | Instant show/hide, no scale | [x] |
| **Mobile Floating Dock (`mobile.rs`)** | Scroll auto-hide & tab switch | `bento::shell::floating_dock` `translate_y(0 <-> 112pt)` + opacity (`200ms`) driven by `set_mobile_scroll_offset`; `floating_dock_item` pill (`fast`) | Instant jump (`0ms`), no slide | [x] |
| **Mobile Action Sheet (`library/cards.rs`)** | Bottom sheet open / dismiss | `bento::ui::action_sheet` `FadeInUp` card entrance + scrim backdrop + `48pt` row washes (`fast`) | Instant appear/dismiss | [x] |
| **Loading / Async** | Library scan & async page/cover decoding | `action_busy` disabled state + `busy` accessibility flag; reader spinner while page decodes | Static busy label/indicator | [ ] |

---

## 5. Accessibility & Keyboard Contract

- Every interactive control uses semantic `bento::ui` wrappers built on `nsh_base` (`button()`, `input()`, `checkbox()`, `switch()`, `menu()`, `popover()`).
- Every icon-only button (`Refresh`, `Select`, `Back`, `Edit`, `Favorite`, `Prev/Next Chapter`, `Quick Settings`, `Fullscreen`, `Minimize`, `Maximize/Restore`, `Close Window`, `Close Dialog`, `Clear Search`, `Zoom In/Out/Reset`, `Jump to Page Confirm`) and the clickable center page indicator (`Jump to page`) carries an explicit `accessibility_label`.
- Status is never conveyed by color alone: reading statuses (`WantToRead` / `Completed` / `OnHold`) pair semantic color with localized text labels in filters, badges, and detail controls.
- **Global & Reader Keyboard Shortcuts (`on_key`)**:
  - `mod+r`: Refresh / rescan comic library (outside Reader)
  - `mod+f`: Focus search input (Library)
  - `escape`: Close topmost popover/context menu/modal dialog (including Page Jump popover via `When::Always`), or exit Reader back to Detail/Library
  - **In Reader**:
    - Single-key reader shortcuts (`Arrow*`, `Space`, `0`, `-`, `=`, `f`) use `When::Auto` so typing digits in the Page Jump input never triggers reader navigation or zoom.
    - `Enter` inside the Page Jump input submits and jumps to the clamped `1..=total` page; `Escape` cancels the popover cleanly without leaving fullscreen or exiting Reader.
    - `ArrowLeft` / `ArrowUp`: Previous page (or Next page in RTL PageFlip) / Scroll up
    - `ArrowRight` / `ArrowDown` / `Space`: Next page (or Previous page in RTL PageFlip) / Scroll down
    - `+` / `=`: Zoom in (+25%)
    - `-`: Zoom out (-25%)
    - `0`: Reset zoom & pan (`1.0x`, `0, 0`)
    - `f` / `F`: Toggle fullscreen (`bento::shell::toggle_window_fullscreen`)
