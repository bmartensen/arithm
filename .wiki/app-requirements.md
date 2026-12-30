---
type: Requirements
title: Product requirements
description: Agreed input, command line, math syntax, visualization and window behavior, with explicit exclusions.
---

# Product requirements

Agreed behavior of Arithm 2.0; open work is tracked in [issues](https://github.com/bmartensen/arithm/issues). Proposals are marked as such and are not commitments.

## Purpose, identity and platforms

- **Arithm** is a compact, fast-starting offline calculator and mathematical expression visualizer for Windows 10/11 x64, distributed through the Microsoft Store as an unsigned MSIX package (signed by Partner Center on submission).
- The application is built in native Rust (`eframe`/`egui` + `egui_plot`) with static MSVC CRT linking so it runs with built-in Windows system libraries only.
- Interface languages are German (`de`) and English (`en`), following the system language by default with an in-app language switcher ([interface text](interface-text.md)).
- The app follows the Windows system light/dark theme with native Windows typography (Segoe UI and Consolas), monochrome vector icons, HiDPI rendering and AccessKit accessibility support.

## Input and workflow

- Opening Arithm focuses the single expression input line immediately so the user can type right away without extra clicks.
- Expressions evaluate live on every edit with no network access.
- A single input line supports multiple semicolon-separated statements, variable definitions and curves (for example `a = 2; sin(a*x); cos(x)`), while also accepting `:=` assignments (`g := sin(x); h := cos(x)`).
- A full-width output bar directly below the input displays either the formatted scalar result (for example `2` for `1+1`), the active plot mode and range, or a localized syntax/evaluation diagnostic when the expression is incomplete or invalid.
- The plot stays permanently visible across the full window width below the output bar.
- Keyboard shortcuts and subtle icon buttons copy the scalar result or rendered plot image and open a compact modal dialog (via the gear icon or `F1`) with tabs for Syntax (including clickable examples covering scalar, 1D, parametric, polar, 2D field and implicit expressions, built-in functions and shortcuts), Settings (theme and language), About details and bundled third-party license notices.

## Command line

The command `arithm` lets terminals, programs and language models calculate and show expressions. `arithm help` ([source](../src/cli/help.txt)) is the full reference and enough to use it without any other source.

- `arithm eval -- "<expression>"` prints the result and never opens a window by itself. `--json` prints one JSON object on one line, `--show` also shows the expression, `--stdin` reads it from standard input, and `--lang de|en` sets the language of messages (default `en`).
- `arithm show -- "<expression>"` shows the expression in the window. `arithm` alone opens the window, `arithm --version` prints the version.
- Exit codes: 0 result or plot, 1 invalid expression, 2 wrong command or option, 3 window not available. With `--json`, each of them comes with a JSON object.
- The JSON format is a contract with other programs. Keys and error codes are never renamed; new ones may be added. Incompatible changes raise `schema`. The output is ASCII with escapes, so the caller's code page does not matter.
- Numbers have the same format as in the window. `value` is `null` for infinite and undefined results.
- No command blocks its caller. Showing ends once the window has taken over the expression, never when it closes, and fails after 15 seconds at the latest. Reading standard input ends after 10 seconds.
- The answer states whether the window now shows the expression (`shown` in JSON, a sentence in plain text). An invalid expression is reported and not shown.
- An open window takes over the expression, replaces the input line, is restored if minimized and comes to the front. If Windows does not allow the keyboard focus to move, it still comes to the top. Opening Arithm normally still opens another window.
- Only programs of the same Windows user in the same session reach the window; nothing listens on the network.
- Expressions are limited to 64 KiB.

## Mathematical engine and syntax

- Custom compact Rust lexer, parser, AST and evaluator.
- Natural mathematical syntax:
  - Standard operators `+`, `-`, `*`, `/`, `^` (right-associative power), `%` (modulo), `!` (factorial), parentheses, unary sign, and implicit multiplication (`2x`, `2(x+1)`, `(x+1)(x-1)`, `2sin(x)`).
  - Built-in constants (`pi`, `e`, `tau`) and standard real math functions (`sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `sinh`, `cosh`, `tanh`, `sqrt`, `cbrt`, `abs`, `sign`, `floor`, `ceil`, `round`, `exp`, `ln`, `log`, `log10`, `log2`, `min`, `max`, `clamp`, `mod`).
  - User-defined constants/variables (`a = 2`) and named functions or curves (`f = sin(x)`, `f(x) = sin(x)`, `g := cos(x)`).
  - Optional range variables (`x_min`, `x_max`, `y_min`, `y_max`, `t_min`, `t_max`) override default plot bounds.
- Automatic mode detection from free variables and expression structure:
  - No free plot variables → **Scalar calculation**.
  - Free variable `x` (direct or via one or more curve expressions) → **2D explicit curve plot** (`y = f(x)`).
  - Tuple expression in `t` (`(cos(t), sin(t))`) → **2D parametric curve plot**.
  - Polar expression (`r = ...` in `theta` or `t`) → **2D polar curve plot**.
  - Free variables `x` and `y` in an expression (`sin(x)*cos(y)`) → **2D scalar field** (heatmap with contour lines).
  - Equation or inequality in `x` and `y` (`x^2 + y^2 = 1`, `x^2 + y^2 <= 4`) → **2D implicit curve / shaded region**.
- Limits on tokens, nesting and calculation steps end every input with a result or an error, never with a crash or a hang.
- Localized parse and evaluation diagnostics without panicking on NaN, infinity, domain errors, division by zero or singularities.

## Visualization and interaction

- Interactive 2D plot area powered by `egui_plot` with mouse-drag pan, mouse-wheel zoom around cursor, double-click or button to reset view, coordinate grid, axes, legend (shown when multiple or named curves are plotted), and live crosshair readout (`(x, y)` or `(x, y) → z` for 2D fields).
- Explicit 1D curves adapt sampling to the visible x-range and break lines cleanly across discontinuities/NaN asymptotes (such as `tan(x)` or `1/x`).
- 2D fields (`f(x, y)`) render a color-mapped heatmap texture (`PlotImage`) overlaid with marching-squares contour lines and a compact value scale, refining dynamically as the user pans or zooms.
- Implicit equations (`LHS = RHS`) extract zero-contour curves via marching squares; inequalities shade the matching region cleanly.

## Persistence and window behavior

- User settings (theme preference, language override, default plot ranges, and window size/position/maximized state) are persisted in Windows app-local storage (`%LOCALAPPDATA%\Arithm\settings.json`), never in the installation directory.
- On launch, saved window bounds are validated against currently connected monitor work areas before window creation; when absent or off-screen, the window centers on the primary monitor. DWM cloaking keeps the window hidden until initial placement and first render settle.

## Exclusions

- The command line reads and writes no files, exports no plot images and has no permanent server.
- No user accounts, cloud sync, telemetry or network access.
- No interactive 3D surface plotting in 2.0 (deferred to keep the app compact and focused on 2D and 2D-field visualization).
- No symbolic computer algebra (CAS), complex numbers, vectors/matrices or physical unit conversions in 2.0 (deferred).
- No Android, Linux or macOS builds in 2.0; Windows 10/11 x64 is the sole target.
- Not a multi-cell notebook or IDE; startup speed and single-line immediacy always take priority over feature breadth.
