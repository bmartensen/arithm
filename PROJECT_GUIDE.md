# Project Guide

What is specific to Arithm. The shared Core policy is `AGENTS.md`, which comes from the [harness](.agents/harness.md) at the version recorded there; this guide adds to it, enables optional harness modules and states deliberate deviations with their reason. Keep it short: knowledge belongs in `.wiki/`, open work in GitHub Issues.

## Product Direction
- **Arithm** is a compact, fast-starting offline calculator and mathematical expression visualizer: type an arithmetic expression such as `1+1` to see `2` immediately, or an expression such as `sin(x)`, `sin(x)*cos(y)` or `x^2 + y^2 = 1` to visualize it right away. It is not a full computer algebra system or notebook environment.
- Priorities: instant launch and direct keyboard-first evaluation first, then clear plotting and mathematical accuracy, then compactness and visual polish.
- Platforms and technology: Windows 10/11 x64 only, distributed through the Microsoft Store as an MSIX package. Built in native Rust (`eframe`/`egui` + `egui_plot`) with a custom compact math parser/AST and Windows SDK MSIX packaging (`makeappx`/`makepri`).
- Interface languages are German and English (system language by default, with a manual switcher), drafted together ([interface text](.wiki/interface-text.md)).

## Harness
- Enabled optional modules: `interface-text`, `store-listings` (see `.agents/harness.md`).
- Skill extensions: none.

## Issue Labels
The harness labels are in `.wiki/repository-rules.md#issues`. Project labels, synced the same way (`.wiki/repository-rules.md#label-sync`):

| Label | Color | Description |
|---|---|---|
| `math` | `5319e7` | Expression parser, AST, evaluation and numerical algorithms |
| `plotting` | `0078d4` | 2D curves, parametric/polar, heatmaps, contours and plot interaction |
| `packaging` | `fbca04` | Windows build, icons, MSIX packaging and Microsoft Store assets |

## Repository
- Visibility: public (`https://github.com/bmartensen/arithm`). Branch protection: enforced as in `.wiki/repository-rules.md#repository-settings`.
- Push owners: any, so forks work.

## Builds, Releases and Publishing
- Checks, release and publish runbooks: `.wiki/development.md`.
- The version is kept in `Cargo.toml` (`<major>.<minor>.<patch>`) and `packaging/msix/AppxManifest.xml` (`<major>.<minor>.<patch>.0`) and raised together.

## Additional Rules
- Preserve third-party copyright and license notices; maintain the bundled third-party license inventory (`licenses/THIRD_PARTY_NOTICES.md`) accessible from the app's About view and update it alongside dependency changes (`tools/generate_notices.ps1`).
- Store user settings in Windows app-local storage (`%LOCALAPPDATA%` / MSIX local state), never next to the executable.

## Deviations from AGENTS.md
- None.
