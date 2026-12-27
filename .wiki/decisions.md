# Durable decisions

Newest dated group first. Entries describe choices that currently govern the project, each with its reason; detailed behavior belongs in requirements and topic pages. A superseded decision is folded into its replacement.

## 2026-12-27

- **Target Windows 10/11 x64 only via Microsoft Store MSIX:** Keeps maintenance minimal and lets UI, shortcuts and packaging stay optimized for an instant-launch desktop utility.
- **Native Rust stack with `eframe`/`egui` + `egui_plot`, static MSVC CRT and Windows SDK `makeappx`:** Yields a self-contained ~5 MB MSIX with zero external DLL dependencies, fast startup, built-in interactive 2D plotting (`egui_plot` + `PlotImage` for 2D fields), HiDPI and AccessKit support, and standard Windows SDK MSIX packaging.
- **Custom compact Rust parser and AST evaluator:** Provides a maintainable, well-tested engine supporting natural math syntax (`2x`, `=`, `:=`), automatic mode detection (scalar, 1D, parametric, polar, 2D field, implicit) and typed localized diagnostics.
- **2.0 visualization scope — interactive 2D curves plus 2D fields and implicit curves:** Covers explicit, parametric and polar 2D curves, `f(x, y)` heatmaps/contours and implicit equations/inequalities within one compact 2D viewport. Interactive 3D surfaces and CAS/complex/vector/unit math are deliberately deferred to keep 2.0 small and focused.
- **Single-line input with persistent left plot and optional right sidebar:** Preserves open-and-type immediacy while supporting multi-statement expressions (`;`), variable definitions and quick access to examples and appearance controls without obscuring the plot. Typed expressions are never persisted on disk; standard in-memory input undo (`Ctrl+Z`) suffices.
- **German and English UI with native Windows typography and system light/dark theme:** Matches sibling Microsoft Store apps and supports bilingual `de-DE` / `en-US` Store listings with minimal string overhead.
- **Adopt harness 3.1 with `interface-text` and `store-listings` modules:** Standardizes skills (`start`, `decide`, `wrap`, `release`, `publish`), wiki memory and Microsoft Store listing maintenance.
