---
name: Emc²
source: desktop/gpui-prototype/src/theme.rs; desktop/gpui-prototype/src/ui.rs
colors:
  light:
    frame: "#f1f2f4"
    pane: "#ffffff"
    raised: "#ffffff"
    soft: "#f3f4f6"
    ink: "#18191c"
    body-ink: "#2d3036"
    nav-ink: "#26292e"
    read-ink: "#454a54"
    muted: "#5c6370"
    rule: "#e6e8ec"
    selected: "#e8eef9"
    accent: "#2459ba"
    primary: "#2459ba"
    primary-hover: "#1c499c"
    primary-ink: "#ffffff"
    control-border: "#7a828f"
    control-hover: "#edf0f4"
    danger: "#b4233c"
    success: "#216a4c"
    warning: "#8a5812"
  dark:
    frame: "#0b0c0e"
    pane: "#111215"
    raised: "#181a1f"
    soft: "#1e2027"
    ink: "#f5f5f7"
    body-ink: "#dcdde2"
    nav-ink: "#e2e3e8"
    read-ink: "#bec2cc"
    muted: "#9aa0ad"
    rule: "#23262d"
    selected: "#1a263b"
    accent: "#7aa2ff"
    primary: "#7aa2ff"
    primary-hover: "#96b6ff"
    primary-ink: "#0b0c0e"
    control-border: "#737a87"
    control-hover: "#262933"
    danger: "#f28b9c"
    success: "#7fd4a8"
    warning: "#e8b974"
typography:
  ui:
    windowsAndLinux: "Geist"
    macOS: ".SystemUIFont (SF Pro)"
    meta: "Geist Mono"
    bodySize: "13px"
    mailBodySize: "15px"
    previewSize: "12px"
    metaSize: "11px"
    readerSubjectSize: "20px"
    formTitleSize: "18px"
radii:
  viewport: "12px"
  viewportTab: "4px"
  control: "6px"
  segment: "4px"
  card: "8px"
  primary: "8px"
  dialog: "10px"
  tooltip: "6px"
---

# Emc² Interface Design System

This file is the single canonical UI specification for the shipping GPUI desktop
app (`desktop/gpui-prototype/`). Every color, radius, font, and layout constant
must match [desktop/gpui-prototype/src/theme.rs](desktop/gpui-prototype/src/theme.rs)
and build from the shared primitives in
[desktop/gpui-prototype/src/ui.rs](desktop/gpui-prototype/src/ui.rs).

See [ADR 0235](docs/adr/0235-canonical-gpui-design-system.md). Older Lumen,
Zen/Arc, and Electron CSS specs in historical ADRs and `legacy/electron/` do
not apply to new desktop UI work.

## Core principles

- **Neutral frame, crisp reading surface.** Light mode pairs a `#f1f2f4` frame
  with a `#ffffff` working pane and `#2459ba` blue accent. Dark mode uses a
  near-black `#0b0c0e` frame, `#111215` pane, `#f5f5f7` white primary text, and
  `#7aa2ff` blue accent.
- **Concentric corner geometry.** The inset working pane uses a **12px** outer
  radius with a 1px edge inset and 7px inner padding (`8px` total inset),
  so the first category tab sits concentrically inside it at a **4px** radius
  (`max(0, 12px - 8px)`). Every other radius derives from this same crisp scale:
  controls `6px`, segmented inner pills `4px`, cards and primary actions `8px`,
  dialogs and composer `10px`, tooltips `6px`.
- **Platform-appropriate typography.** Windows and Linux embed variable **Geist**
  (`desktop/gpui-prototype/fonts/Geist.ttf`). macOS uses Apple's native
  **SF Pro** via GPUI's `.SystemUIFont` (`.AppleSystemUIFont`). All platforms
  embed **Geist Mono** for counts, timestamps, keyboard shortcuts, and code.
- **Quiet controls and focus.** Buttons, icon controls, dropdowns, and shortcut
  hints carry no harsh resting borders and no padded outer focus halo. Secondary
  actions use quiet tonal fills (`soft` -> `control_hover`); only primary actions
  (`New message`, `Send`, `Download`) use the solid `primary` fill. Keyboard
  navigation reveals a 1px `ink` border on the reserved transparent border slot
  so focus never shifts layout; pointer clicks never leave a focus ring.
- **Contrast guaranteed by tests.** Both Light and Dark palettes must pass all
  WCAG AA contrast checks in `theme::tests::canonical_controls_meet_aa_in_both_appearances`,
  including sidebar selection over the opaque frame and all six category inks.

## Typography scale

| Role | Font | Size | Weight |
| --- | --- | --- | --- |
| Interface text & buttons | Inter / SF Pro | 13px | 400 (500 active/buttons) |
| Mail body & message editor | Inter / SF Pro | 15px (1.65 line height) | 400 |
| Reader subject | Inter / SF Pro | 20px | 600 |
| Form & section titles | Inter / SF Pro | 18px | 600 |
| Previews & descriptions | Inter / SF Pro | 12px | 400 |
| Counts, dates, shortcuts | Geist Mono | 11px | 400 |

## Shell and layout geometry

| Token | Value | Purpose |
| --- | --- | --- |
| `SIDEBAR_WIDTH` | `208px` | Collapsible source rail (Workspace, Mail, Accounts) |
| `HEADER_HEIGHT` | `40px` | Single compact top bar with centered search (`480px` max) |
| `FRAME_GAP` | `8px` | Gap around the inset working viewport |
| `VIEWPORT_RADIUS` | `12px` | Outer corner radius of the working pane |
| `VIEWPORT_TAB_RADIUS` | `4px` | Concentric corner radius of category tabs inside the pane (`12px - 8px`) |
| `NAV_HEIGHT` | `30px` | Sidebar navigation row height |
| `FOOTER_HEIGHT` | `42px` | Sidebar footer (sync status + Settings) |
| `LIST_TOOLBAR_HEIGHT` | `38px` | Mail list action/selection bar |
| `COMPACT_ROW_HEIGHT` | `38px` | Full-width single-line mail row |
| `ROW_HEIGHT` | `54px` | Split-pane two-line mail card |
| `READER_MEASURE` | `620px` | Centered maximum reading measure |
| `SETTINGS_RAIL_WIDTH` | `232px` | Settings section navigation rail |
| `SETTINGS_MEASURE` | `640px` | Settings content column max width |

## Brand marks

Use the approved vector lockups in `public/brand/` (`lockup-mass.svg` on light
frames, `lockup-lumen.svg` on dark frames) inside the sidebar header at
`82px` width, preserving aspect ratio. Desktop icons use the dark icon tile
(`build/icon.ico`, `build/icon.icns`, `build/icon.png`).

## Shared component rules

All GPUI views must import shared controls from `desktop/gpui-prototype/src/ui.rs`
rather than duplicating styles inline:

- `ui::action_button` (`Primary`, `Secondary`, `Ghost`) for form and dialog actions
- `ui::text_button` and `ui::icon_button` for inline and toolbar actions
- `ui::segmented_group` and `ui::segment_tab` for theme/view switches
- `ui::switch` for boolean toggles
- `ui::card` and `ui::setting_row` for grouped settings and workspace sections
- `ui::count_badge`, `ui::shortcut_hint`, `ui::text_line` for compact text

## Semantics preserved across views

- **Sidebar group order:** Workspace, Mail, Accounts ([ADR 0139](docs/adr/0139-brand-shape-and-color-in-neutral-interface.md)).
- **Inbox categories:** Primary, Social, Promotions, Newsletters, Transactions, Updates ([ADR 0024](docs/adr/0024-inbox-category-tabs.md)). Category inks use `palette().category_ink` with Primary matching the blue accent.
- **Mail rows:** Full width renders a single 38px row (avatar/checkbox hover swap, sender, subject + quieter preview, date, hover actions). Split view renders 54px two-line cards. Unread rows use heavier sender/subject weight in primary ink; read rows use regular weight in `read_ink`.
- **Privacy & images:** Remote images load by default; the toolbar toggle hides them locally. Privacy mode masks identities/logos and starts with images hidden for that session ([ADR 0127](docs/adr/0127-default-images-and-flush-mail-list.md)).
- **Window chrome:** The outer frame is opaque (`#f1f2f4` light / `#0b0c0e` dark) across Windows, macOS, and Linux so rounded viewport and control corners antialias cleanly without translucent alpha-blending halos.
