---
type: Decisions
title: Durable decisions
description: Choices that currently govern the project and their reasons, newest first.
---

# Durable decisions

Newest dated group first. Entries describe choices that currently govern the project, each with its reason; detailed behavior belongs in requirements and topic pages. A superseded decision is folded into its replacement.

## 2026-12-31

- **Command line as a program of its own:** `arithm.exe` is a small console program and `arithm-app.exe` the window. Terminals wait only for console programs and pass on their output and exit code, and calculating starts without the graphics stack. The app execution alias keeps `arithm` as the one name for callers.
- **Named pipe between command and window:** Its access rights admit only the current Windows user, it refuses remote clients, and the answer tells the command that the window has taken over the expression. Every window listens, so none has a special role and closing one needs no handover.

## 2026-12-28

- **Single-line input with full-width plot and consolidated modal dialog:** Preserves open-and-type immediacy and keeps the plot unobstructed while grouping clickable syntax examples, settings (theme and language), About details and bundled third-party notices behind one gear icon (`F1`), removing the separate sidebar.

## 2026-12-27

- **Target Windows 10/11 x64 only via Microsoft Store MSIX:** Keeps maintenance minimal and lets UI, shortcuts and packaging stay optimized for an instant-launch desktop utility.
- **Native Rust stack with `eframe`/`egui` + `egui_plot`, static MSVC CRT and Windows SDK `makeappx`:** Yields a self-contained ~5 MB MSIX with zero external DLL dependencies, fast startup, built-in interactive 2D plotting (`egui_plot` + `PlotImage` for 2D fields), HiDPI and AccessKit support, and standard Windows SDK MSIX packaging.
- **Custom compact Rust parser and AST evaluator:** Provides a maintainable, well-tested engine supporting natural math syntax (`2x`, `=`, `:=`), automatic mode detection (scalar, 1D, parametric, polar, 2D field, implicit) and typed localized diagnostics.
- **2.0 visualization scope — interactive 2D curves plus 2D fields and implicit curves:** Covers explicit, parametric and polar 2D curves, `f(x, y)` heatmaps/contours and implicit equations/inequalities within one compact 2D viewport. Interactive 3D surfaces and CAS/complex/vector/unit math are deliberately deferred to keep 2.0 small and focused.
- **German and English UI with native Windows typography and system light/dark theme:** Matches sibling Microsoft Store apps and supports bilingual `de-DE` / `en-US` Store listings with minimal string overhead.
- **Adopt the harness with `interface-text` and `store-listings` modules:** Standardizes skills (`ticket`, `decide`, `wrap`, `release`), wiki memory and Microsoft Store listing maintenance.
