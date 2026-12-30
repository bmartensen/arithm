# Changelog

User-visible changes by released version, newest first. Intermediate builds are folded into the next listed version. Current behavior is documented in the [wiki](.wiki/index.md).

## 2.2.0

- Added the command `arithm` for terminals, other programs and language models: `arithm eval` calculates and prints the result as text or JSON, `arithm show` shows an expression with its plot in the Arithm window, and `arithm help` explains the complete interface.
- An open window takes over an expression from the command line and comes to the front.
- Expressions that would take too long to calculate now end with an error message.

## 2.1.2

- Consolidated the sidebar into the modal dialog, integrating examples into Syntax and moving theme and language controls into a dedicated Settings tab accessible from the gear button (`F1`).
- General UI improvements and refreshed screenshots.

## 2.1.1

- Display error messages in the output bar as plain text without a leading bullet.
- Fixed UTF-8 character encoding in bundled third-party license texts.

## 2.1.0

- Redesigned the Syntax, About, and Licenses dialog with clickable grouped syntax examples, a built-in function and shortcut overview, and a searchable component and license viewer.
- Fixed plot scaling when resizing the window diagonally on 1:1 aspect-ratio plots and improved Windows rendering stability during live resizing using DirectX 12.
- General UI improvements and refreshed screenshots.

## 2.0.5

- Added light-theme unplated taskbar icon assets for Windows 10/11 and linked the public repository in the About dialog.

## 2.0.4

- Removed persistent expression history from the sidebar and settings so typed expressions are never stored on disk (standard in-memory undo/redo stays available).

## 2.0.3

- Hardened the expression parser and evaluator against deeply nested inputs, malformed numbers, `NaN` bounds in `clamp`, `min`/`max` `NaN` propagation, and variable reassignments.
- Added upfront argument-count and nested-tuple checks for plotted expressions and separated `==` comparisons from `=` assignments.

## 2.0.2

- Native Rust Windows 10/11 x64 desktop calculator and 2D mathematical expression plotter packaged as a self-contained Microsoft Store MSIX.
- Live calculation and plotting as you type with natural syntax (`2x`, constants, variables, named curves, `=` and `:=`, custom plot bounds) and automatic mode detection.
- Interactive 2D curve plotting (explicit, multi-curve, parametric, polar) with pan, cursor-centered zoom, crosshair readout and clean asymptote splitting.
- Automatic 2D scalar field visualization (heatmap with marching-squares contour lines and live `(x, y) → z` readout) and implicit 2D equations and inequalities (`x^2 + y^2 = 1`, `x^2 + y^2 <= 4`).
- German and English interface with native Windows typography, system light/dark theme, optional right sidebar with history and example pills, clipboard copy, validated window geometry persistence with flicker-free startup, and built-in syntax reference and third-party license notices.
