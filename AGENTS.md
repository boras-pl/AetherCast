# AetherCast — Agent Instructions

## Quick Start

```bash
cargo build          # compile (Slint compiles via build.rs)
cargo run            # run desktop app
```

Single binary, no workspace. Slint UI files live directly in `src/`.

## Architecture

```
src/
├── main.rs                 # Entry point, provider chain, Slint bindings
├── app.slint               # Main window: header, tab bar, if-based tab switching
├── today.slint             # Today tab (Rectangle → ScrollView → VerticalLayout)
├── tomorrow.slint          # Tomorrow tab (inherits TodayTab)
├── week.slint              # Week tab (Rectangle → VerticalLayout → ListView)
├── about.slint             # About tab (Rectangle → ScrollView → VerticalLayout)
├── shared.slint            # WeatherIcon, InfoCard, HumidityBar, TabButton, LoadingSpinner
├── weather-data.slint      # export struct WeatherData (shared type)
├── config/                 # TOML config loading (~/.config/AetherCast/)
├── logging/                # tracing-subscriber setup (console + file logs → ~/.local/share/AetherCast/app/app.log)
├── models/weather.rs       # Rust data models
└── services/               # 5 weather providers + mock (fallback chain in main.rs)
```

Tab switching uses `if` conditional elements (stable Slint feature) — false branches are removed from the layout entirely, so no leftover space.

## Visual Design System ("Aether" sky theme)

- Header: `@linear-gradient(115deg, #42A5F5 0%, #5C6BC0 55%, #8E5AC8 100%)` plus decorative
  radial "cloud orbs" (semi-transparent white circles) drawn under the header content.
- Page background: `@linear-gradient(180deg, #F6F9FC 0%, #EAF0F7 100%)` on the Window and every tab root.
- Cards: face = `@linear-gradient(180deg, #FFFFFF 0%, #F7FAFE 100%)`, border `#E4E9F2`, radius 16px;
  soft shadow = radial-gradient blob child drawn *behind* the face (root Rectangle stays transparent
  so the blob can bleed outside the bounds).
- Ink `#263238`, secondary `#78909C` / muted `#90A4AE`, accent `#1565C0`.
- Tabs are pills: inset face rectangle inside each TabButton, hover/press states read from
  `TouchArea` (`ta.has-hover`, `ta.pressed`), with `animate` on background/border/opacity.
- Today/Tomorrow and About tabs scroll (ScrollView); Week uses ListView.
- Error banner and loading overlay are `if` conditional elements (never `visible:` — see gotchas).
- The window auto-follows content preferred size until the user resizes it, so keep
  `min-width` equal to `preferred-width` (550px): narrow tab content (~340-420px) would
  otherwise shrink the window on every tab switch.

## Slint Gotchas (High Cost When Missed)

- **Gradient macros need the `@` prefix**: `@linear-gradient(115deg, #42A5F5 0%, ...)`,
  `@radial-gradient(circle, ...)` — only the `circle` shape is supported (no `ellipse`), and
  `at x y` gradient positions reject percentages.
- **Layout children stretch by default**: pin `vertical-stretch: 0` on Texts/Rectangles that must
  keep their preferred height, or extra layout space inflates them (shows up as mysterious gaps).
- **ScrollView `content-height` defaults to the layout *minimum***: components inside need
  `min-height` equal to their preferred height, or content squashes instead of scrolling.
- **ListView squashes its rows**: give row rectangles an explicit `min-height`, and don't nest
  components that carry a `min-height` (e.g. InfoCard) inside rows — they overflow the squashed
  row and misalign that row's columns against its neighbours.
- **Percentages only work on width/height/preferred-width/preferred-height**; for x/y use
  `parent.width * 0.1` style multiplication.
- **TouchArea**: `pressed` and `has-hover` are properties, not callbacks; id shorthand is
  `ta := TouchArea { ... }` (`id: ta;` inside TouchArea fails to compile).
- **Layout elements have no `background`/`border-radius`**; `Rectangle` has no
  `horizontal-alignment`/`vertical-alignment` (Text-only).
- **Components in the same file must be declared before use** — put helper components on top.
- **Transforms** (`transform-rotation`, `transform-scale`, `transform-origin`) exist but are
  unavailable on the software renderer (we use femtovg, so they work here).

- **Avoid experimental Slint features** (`match`, `interfaces`) — they need `SLINT_ENABLE_EXPERIMENTAL_FEATURES=1` and carry no stability guarantees; stable `if` conditionals cover tab switching.
- **Never use `vertical-stretch: 1` on the inner `VerticalLayout` of a `ScrollView`** — it pins content to the viewport, removing scroll.
- **Never use `preferred-height: 0` on a `ScrollView` or its parent component** — collapses the entire scrollable area. Use `vertical-stretch: 1` alone.
- **`visible: false` still consumes layout space** — use `if` conditional elements for tab content, not per-child `visible:` bindings.
- **`for` loops use `:` not `{}`** — `for day in week-data : Rectangle { ... }`
- **`if` elements use `:` not `{}`** — `if subtitle != "" : Text { text: subtitle; }`
- **Array types use `[Type]`** — not `<Type>`.
- **Component inheritance uses `inherits`** — never `extends`.
- **`clone_strong()`** on Slint component handles — not `.clone()`.
- **`in property`** for externally-settable properties; plain `property` is internal only.
- **`ListView` for `for` loops**, `ScrollView` for general scrollable content.
- **Struct fields with hyphens** (`temp-min`) become snake_case in Rust (`temp_min`).
- **`padding` only works on layout elements** — on a `Rectangle` it compiles but is silently ignored (slint-build warns "padding only has effect on layout elements"); put padding on an inner layout instead.

## Rust + Slint Integration

- **Name collision**: Slint generates types like `WeatherData`. Rust types are in modules (`weather::WeatherData`). Never glob-import `models::weather::*`.
- **`SharedString` is never `Option`** — convert Rust `Option` explicitly.
- **`ModelRc::from(Rc<VecModel<T>>)`** is the correct conversion path for list data.
- **Callback setters return `()`** — no `?` or `.ok()`.
- **Slint components are not `Send`** — run fetch synchronously on the event loop thread, or spawn a thread with its own Tokio runtime.
- **`app.show()` must come before `slint::run_event_loop()`** in `main.rs`.

## Dependencies (Current Versions)

| Crate | Version | Notes |
|-------|---------|-------|
| slint | 1.18 | `backend-default`, `renderer-femtovg` features |
| slint-build | 1.18 | File-based compile in `build.rs` |
| reqwest | 0.13 | `rustls` feature (not `rustls-tls`) |
| toml | 1 | TOML 1.1 spec |
| dirs | 7 | |
| thiserror | 1 | Direct dep pinned to 1.x; transitive deps split between 1.x and 2.x (both coexist in Cargo.lock) |
| Rust edition | 2024 | |

## Provider Fallback Chain

`fetch_weather_sync()` in `main.rs` tries providers in config order, then adds Open-Meteo, wttr.in, and any configured API-key providers as fallbacks. Mock provider is always last. Each failure logs `WARN` and continues.

## What's Not Done

- Test coverage is minimal: only 2 unit tests in `config/app_config.rs` (`tempfile` is the only dev-dependency).
- No `.desktop` file for Linux desktop integration.

## CI

`.github/workflows/release.yml` — GitHub Actions release workflow (ubuntu-26.04 runner).
