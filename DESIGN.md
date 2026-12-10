# Mango Design Document

## 1. Product Purpose & Targets

**Mango** (`nsh-app-mango`) is a lightweight, high-performance native desktop local manga & novel reader built on **Native Shell (NSH 0.8.0)**, **`Bento` (`v1.11.0`)**, and **`Mochi` (`v1.3.0`)**.

- **Primary target**: Windows desktop (`minSize: 900x600`, hidden `48px` native title bar, pointer + keyboard-first workflow, bilingual `zh-CN` / `en-US`).
- **Secondary compatibility**: macOS and Linux desktop targets compile cleanly with cross-platform directory pickers and file-manager integration (`bento::shell::open_directory`).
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

### Main Shell (Library / Favorites / Detail / Settings)

```text
+------------------------------------------------------------------------------+
| [logo-mark] Mango [v1.1.1]    [Search...] [Scan] [Select]   [Lang] [S/L/D]   | 48px Hidden Title Bar
+--------------------+---------------------------------------------------------+
| Sidebar (208px)    | Active Workspace View (flex_1)                          |
|  - Library         |   - Library / Favorites: Continue Reading banner,       |
|  - Favorites       |     Filter pills, Sort controls, Batch bar (in Select), |
|  - Settings        |     virtual_list responsive SeriesCard grid             |
|                    |   - Detail: Toolbar (Back/Edit/Status/Star), Hero Cover |
|  ---               |     & Metadata, Continue Reading CTA, Inline Edit form, |
|  - About...        |     virtual_list Chapter grid                         |
|  [Scan Status]     |   - Settings: Mode/Layout/Fit/RTL/AutoRead/Lang/Theme/  |
|                    |     Comic Root Directories (Add/Open/Remove)            |
+--------------------+---------------------------------------------------------+
  Overlays: Quick Edit Modal | Cover Picker Modal | About / Update Dialog | Notice Toast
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

1. **Title Bar (`48px`, `bento::shell::title_bar_shell`)**
   - Hidden when `Route::Reader` is active so reading uses 100% of the window; visible in Library, Favorites, Detail, and Settings.
   - Left: `logo-mark.svg` + `Mango` + `v1.1.1` pill via `title_bar_brand_clickable`.
   - Center: Contextual route title or search input (`search_input_reactive`).
   - Right: Quick locale toggle (`中文` / `EN`) + `bento::shell::title_bar_right_with_theme` (`System / Light / Dark`).
2. **Sidebar (`208px`, `theme().sidebar`)**
   - Uses `bento::ui::sidebar_nav_item_reactive` for `Library`, `Favorites`, `Settings` (with live counts/badges), plus an `About…` button and scanning/library summary footer.
3. **Library & Favorites Grid**
   - Optional `Continue Reading` banner linking directly to the last-read series/chapter.
   - Filter bar (`All`, `WantToRead`, `Completed`, `OnHold`, and `Favorites` in Library) using `filter_chip`.
   - Sort controls (`Name` / `Status` with ascending/descending toggle) + `Select` mode toggle (Library).
   - When `Select` mode is active with >=1 selected card, reveals the Batch Action Bar (`Selected N`, `Favorite`, `Set Status`, `Exit Select`). Note: destructive/disk-renaming standardization is intentionally omitted.
   - Virtualized grid rows (`virtual_list`) of fixed-geometry `SeriesCard`s (184×264pt, cover image, favorite badge with `star-active`, status dot + explicit status text/count, zero per-row signals).
   - Right-click `styled_context_menu` on cards: Toggle Favorite, Set Status submenu/items, Quick Edit.
4. **Series Detail**
   - Top toolbar: Back button, Edit toggle, Status segmented pills, Favorite star toggle.
   - Hero section: 176×248pt cover (with clickable camera overlay when editing to open Cover Picker), Title, Author, Language, Type, Chapter count, Tag pills, Summary, and `Continue Reading` CTA showing last chapter & page.
   - Inline Edit panel: Name, Author, Language, Type, `bento::ui::tag_input` for Tags, `textarea` for Summary, Save/Cancel buttons.
   - Virtualized Chapter Section: Comics render a 4-column thumbnail grid (`h=200pt` with cover preview, title, page count); Novels render a compact 2-column chapter list (`h=44pt` rows with tabular index, title, active reading badge, and character count / illustration tag, zero thumbnail placeholders).
5. **Immersive Reader**
   - Switches the window to frameless chrome (`mochi::hud::bind_frameless_reader_chrome`, `WindowFrameStyle::None`) while `Route::Reader` or `Route::NovelReader` is active (preserving exact visible bounds in normal mode and restoring `WindowFrameStyle::Default` + `48px` hidden title bar upon exit), and renders native-hit-tested (`window_control`) Minimize, Maximize/Restore, and Close buttons inside the floating top HUD bar (hidden in fullscreen). Toggling the reader HUD hides the top-right window controls together with the HUD bar so zero chrome floats over comic pages.
   - Always renders with the dark palette (`reader_dark(...)` locking `theme()` tokens and `reader-*` tokens to their `.dark` values) regardless of whether the outer application theme is `System`, `Light`, or `Dark` — including canvas, HUD bars, window controls, tooltips, segmented controls, switches, Chapter Picker, Quick Settings, and Page Jump popover.
   - Uses `reader-canvas` background; supports **Scroll** (vertical virtualized strip of pages) and **PageFlip** (Single or Double spread, respecting `RTL` reading direction).
   - Fit modes: `Width`, `Height`, `Best`, `Actual`. Zoom `0.25..=5.0` with pan offsets (`pan_x`, `pan_y`) and reset (`0` key or toolbar reset button).
   - Supports `Mochi v1.3.0` reader bottom status bar (clock, battery, chapter/page progress; toggleable in Settings and Reader Quick Settings), `manga_scroll_gap` (page gap toggle in Scroll mode), seamless `prev_chapter_at_end` when turning backward from page 1 of a chapter, single-page image export (`save_page_bytes_dialog` supporting both folder files and `.cbz`/`.zip` archive entries), and novel vertical padding / paragraph spacing controls.
   - Settings → Appearance supports dynamic theme accent switching (`bento::ui::accent_color_picker` curated presets + custom `#RRGGBB` hex input, preserving Mango's default blue palette as `"default"`).
   - Clicking/double-clicking canvas toggles HUD (`hud_visible`); `styled_popover` hosts Chapter Picker (when >1 chapter), Quick Settings (Mode, Layout, Fit Mode, RTL, Zoom Reset), and **Page Jump** (clicking the center `current / total` pill opens a compact dark numeric input popover anchored above the pill, auto-focused with current page placeholder; Enter or confirm button jumps to `1..=total` clamped cleanly in both Scroll and PageFlip modes, aligning to spread start in Double mode; Escape or clicking outside cancels without exiting Reader or breaking reader shortcuts).
   - Preloads current page + next 4 pages asynchronously via `image_loader` and saves reading progress with 500ms debounce (plus immediate flush on chapter switch or exit).
6. **Modals & Overlays**
   - **Quick Edit Modal** (`bento::ui::modal_dialog`): Edit series Name, Author, Language, Type, Tags (`tag_input`), Summary.
   - **Cover Picker Modal** (`bento::ui::modal_dialog`): Upload custom local image via file dialog or choose from first 3 chapters' pages (grid of thumbnails).
   - **About & Update Dialog** (`bento::updater::about_dialog`): Displays Mango metadata, license, GitHub repo, and GitHub Releases SemVer update checker.
   - **Notice Toast** (`bento::shell::NoticeCenter`): Bottom-centered non-blocking feedback (3s info/ok/warn, 6s error).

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
| **Notice Toast** | Scan complete / error / saved toast | `bento::ui::notice_toast` bottom-edge reveal (`base`, ease-out) | Instant appear/dismiss | [ ] |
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
