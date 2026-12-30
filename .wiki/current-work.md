---
type: Status
title: Current work
description: Released version, implemented state, verification and known limits.
---

# Current work

The current state of the product and the repository. Open work is in [GitHub Issues](https://github.com/bmartensen/arithm/issues), version history in the [changelog](../CHANGELOG.md).

## Release

**Arithm 2.2.0**, tag `v2.2.0` on `main`.

## Implemented state

Arithm is a native Rust Windows x64 application built with `eframe`/`egui` and `egui_plot` and linked statically against the MSVC C runtime (`+crt-static`). Opening the app focuses a single expression input line immediately and evaluates live on every edit:

- **Math engine (`src/math/`):** custom lexer, parser, AST, evaluator, typed localized diagnostics and automatic mode detector supporting arithmetic, right-associative powers, factorials, implicit multiplication (`2x`, `2sin(x)`), constants (`pi`, `e`, `tau`), built-in real functions, semicolon-separated statements, variables, named curves (`=` and `:=`), `x_min`/`x_max`/`y_min`/`y_max`/`t_min`/`t_max` range overrides, tuples, polar equations, and relations (`=`, `<`, `<=`, `>`, `>=`).
- **Visualization (`src/plot/`, `src/app.rs`):** interactive `egui_plot` viewport with pan, cursor-centered zoom, view reset, reversible 1:1 aspect-ratio scaling across window resizes, crosshair coordinate readout, discontinuity splitting across asymptotes (`tan(x)`, `1/x`), multi-curve legends, parametric and polar curves, 2D scalar field heatmaps (`PlotImage`) with marching-squares contours and live `(x, y) → z` readout, and implicit 2D curves/shaded inequalities with coarse-to-crisp refinement while panning.
- **Command line (`src/cli/`, `src/remote.rs`, `src/bin/arithm.rs`):** `arithm.exe` with `eval`, `show`, `help` and `--version`, plain and JSON output, stable error codes with positions, and handover of expressions to an open or new window (`arithm-app.exe`) through a named pipe for the current user. The MSIX declares the app execution alias `arithm.exe`.
- **UI, window management, localization & packaging (`src/i18n.rs`, `src/notices.rs`, `src/storage.rs`, `src/theme.rs`, `src/window.rs`, `media/Arithm.svg`, `packaging/msix/`, `tools/`):** German and English UI following [interface text](interface-text.md), native Windows typography (Segoe UI and Consolas), DirectX 12 low-power/low-latency rendering on Windows, monochrome vector icons, system light/dark theme, full-width plot canvas, validated window geometry persistence with centered fallback and flicker-free DWM startup reveal, MSIX-safe app-local settings in `%LOCALAPPDATA%\Arithm\settings.json`, result/plot clipboard copy, centered modal dialog (opened via gear icon or `F1`) with grouped clickable syntax examples, built-in function and shortcut reference, segmented theme and language settings, About metadata with app icon and public repository link, and structured searchable third-party component and collapsible license text views parsed from `licenses/THIRD_PARTY_NOTICES.md`, vector-generated multi-size icon and Store assets, bilingual 1280×720 light-mode Store screenshots, and unsigned Windows Store MSIX packaging (`tools/build_msix.ps1`).

## Verification

Automated checks in [development](development.md) (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `tools/build_msix.ps1`) cover lexer/parser/precedence/diagnostics, built-in functions, domain/`NaN` safety, nesting and recursion limits, mode classification, 1D asymptote splitting, parametric and polar sampling, marching-squares contour extraction, 2D scalar field and implicit inequality rendering, reversible 1:1 plot resize scaling, DE/EN localization parity, clickable syntax-example evaluation and diagnostic formatting, bundled third-party notice parsing, command line output, error codes, help contents, argument and pipe input and window handover, settings round-trip persistence, monitor-bounds window validation/centering, and MSIX manifest/version/package creation.

## Known limits

- Windows decides whether a background program may move the keyboard focus. Otherwise the window comes to the top without the focus.
- Interactive 3D surfaces, symbolic CAS, complex numbers, vectors/matrices, and unit conversions are intentionally outside 2.0 scope.
