---
type: Store Listing
title: Microsoft Store
description: Every Partner Center field, listing text and image for Arithm.
---

# Microsoft Store

Everything Partner Center asks for when submitting Arithm, in the order of its pages. Rules for this page: [store listings](store-listings.md).

## Product identity

Reserved name **Arithm**. The package identity is not secret and lives in `packaging/msix/AppxManifest.xml`:

| Field | Value |
|---|---|
| Package/Identity/Name | `58153Martensening.com.Arithm` |
| Package/Identity/Publisher | `CN=95F712C4-BF0B-424B-BFD9-2B54E79107E3` |
| Package/Properties/PublisherDisplayName | `Martensening.com` |
| Package Family Name (PFN) | `58153Martensening.com.Arithm_z29ghsf4hz9sg` |
| Package SID | `S-1-15-2-3378509183-1137872049-930844696-663709423-2928971989-1245373443-1982508337` |

Store ID **9PNBHZ0CLSXR**: `https://apps.microsoft.com/detail/9PNBHZ0CLSXR`.

## Pricing and availability

| Field | Value |
|---|---|
| Markets | All markets |
| Visibility | Public audience, discoverable in the Store |
| Pricing | Free |
| Free trial | No free trial |
| Release date | As soon as it passes certification |

## Properties

| Field | Value |
|---|---|
| Category | Utilities & tools |
| Personal information | No, offline calculator and expression plotter without accounts or telemetry |
| Privacy policy URL | `https://martensening.com/privacy.php`, the publisher's shared policy |
| Website | `https://martensening.com/` |
| Support contact info | `info@martensening.com` |
| Product declarations | None ticked |
| Minimum hardware | None |
| Recommended hardware | None |

## Age ratings

IARC questionnaire, app category Utility. All content questions answered "No" (offline math utility with no network access or user-generated content). Expected result: All Ages / USK 0 (`TBD` once completed in Partner Center).

## Packages

Unsigned Store MSIX package `.work/Arithm-2.2.0.msix` (Windows 10/11 x64, `Windows.Desktop` MinVersion `10.0.17763.0`), built via `.\tools\build_msix.ps1` as documented in [development](development.md). Partner Center signs the package on submission.

## Store listing en-US

**Product name:** Arithm

**Description:**

> Arithm is an offline calculator and 2D function plotter for Windows.
>
> Type an expression such as 1+1 to see the result immediately, or sin(x) to plot the curve. Arithm recognizes numbers, one or more 2D curves, parametric and polar curves, 2D scalar fields with contour lines, and implicit curves or regions.
>
> Pan and zoom the plot, read coordinates and field values at the cursor, and copy results or plots to the clipboard. Arithm works offline without accounts or telemetry.
>
> With the command arithm, terminals, scripts and AI assistants can calculate and show plots in the Arithm window. "arithm help" explains how.

**What's new in this version:** New command line: with the command arithm, terminals, scripts and AI assistants can calculate and show plots in the Arithm window. "arithm help" explains how.

**Product features:**

- Live calculation and plotting as you type
- Variables, constants, implicit multiplication and custom plot ranges
- Explicit, parametric, polar and implicit 2D curves plus 2D scalar fields with contours
- Built-in examples and clipboard export, completely offline
- Command line with text and JSON output for scripts and AI assistants

**Screenshots** (`media/screenshots/en-US/`, 1280×720, in this order, with captions):

1. `01-curves.png`: Damped wave with Gaussian envelope
2. `02-field-2d.png`: Two-source 2D wave interference field with contour lines
3. `03-implicit-2d.png`: Implicit 2D curve and region

**Store logos:** `media/store-logos/` (`poster-720x1080.png`, `boxart-1080x1080.png`, `tile-300x300.png`, `tile-150x150.png`, `tile-71x71.png`), generated from `media/Arithm.svg` via `tools/generate_msix_assets.ps1`.

**Short description:** Offline calculator and 2D mathematical expression plotter.

**Additional system requirements:** None

**Search terms:** calculator, graphing calculator, math plotter, function grapher, contour plot, implicit curve, offline math

**Copyright and trademark info:** © Björn Martensen

**Additional license terms:** MIT License (bundled third-party notices in About)

**Developed by:** Martensening.com

## Store listing de-DE

**Product name:** Arithm

**Description:**

> Arithm ist ein Offline-Rechner und 2D-Funktionsplotter für Windows.
>
> Gib eine Rechnung wie 1+1 ein, um das Ergebnis direkt zu sehen, oder sin(x) für die passende Kurve. Arithm erkennt Zahlen, eine oder mehrere 2D-Kurven, parametrische und polare Kurven, 2D-Skalarfelder mit Konturlinien sowie implizite Kurven und Flächen.
>
> Verschiebe und zoome die Ansicht, lies Koordinaten und Feldwerte am Mauszeiger ab und kopiere Ergebnisse oder Grafiken in die Zwischenablage. Arithm arbeitet offline ohne Konto und ohne Telemetrie.
>
> Mit dem Befehl arithm können Terminals, Skripte und KI-Assistenten rechnen und Grafiken im Arithm-Fenster anzeigen. „arithm help“ erklärt, wie es geht.

**What's new in this version:** Neue Kommandozeile: Mit dem Befehl arithm können Terminals, Skripte und KI-Assistenten rechnen und Grafiken im Arithm-Fenster anzeigen. „arithm help“ erklärt, wie es geht.

**Product features:**

- Berechnung und grafische Darstellung direkt beim Tippen
- Variablen, Konstanten, implizite Multiplikation und eigene Achsenbereiche
- Explizite, parametrische, polare und implizite 2D-Kurven sowie 2D-Skalarfelder mit Konturen
- Beispiele und Export in die Zwischenablage, vollständig offline
- Kommandozeile mit Text- und JSON-Ausgabe für Skripte und KI-Assistenten

**Screenshots** (`media/screenshots/de-DE/`, 1280×720, in dieser Reihenfolge, mit Bildunterschriften):

1. `01-kurven.png`: Gedämpfte Welle mit Gauß-Hüllkurve
2. `02-skalarfeld-2d.png`: 2D-Welleninterferenzfeld zweier Quellen mit Konturlinien
3. `03-implizit-2d.png`: Implizite 2D-Kurve und Fläche

**Store logos:** `media/store-logos/` (`poster-720x1080.png`, `boxart-1080x1080.png`, `tile-300x300.png`, `tile-150x150.png`, `tile-71x71.png`), erzeugt aus `media/Arithm.svg` mit `tools/generate_msix_assets.ps1`.

**Short description:** Offline-Rechner und 2D-Funktionsplotter für mathematische Ausdrücke.

**Additional system requirements:** Keine

**Search terms:** Taschenrechner, Funktionsplotter, Graphenzeichner, Mathematik, Konturplot, implizite Kurven, Offline

**Copyright and trademark info:** © Björn Martensen

**Additional license terms:** MIT-Lizenz (gebündelte Drittanbieter-Hinweise unter Über)

**Developed by:** Martensening.com

## Submission options

**Publishing hold options:** Publish manually after certification, once the same version is released on GitHub.

**Notes for certification:**

> Open Arithm and type `1+1` into the focused input box to see `2` immediately. Type `sin(x)` for a 2D curve, `sin(x)*cos(y)` for a 2D heatmap with contours, or `x^2 + y^2 = 1` for an implicit circle. Click the gear icon on the right (or press `F1`) to try built-in syntax examples or switch language and theme.
>
> The package declares the app execution alias `arithm.exe`. In a terminal, `arithm eval -- "1+1"` prints `2`, and `arithm show -- "sin(x)"` shows the curve in the Arithm window.

**Restricted capabilities:** `runFullTrust` (standard Win32 desktop app with a window and a command line program, packaged as MSIX).

## Images

`media/Arithm.ico` (multi-size 16–256 px) and all MSIX package tile and logo PNGs are rendered deterministically from the vector source `media/Arithm.svg` using `tools/generate_msix_assets.ps1` (`examples/render_icons.rs`). Store listing screenshots (1280×720) are rendered deterministically with synthetic demo expressions using `examples/capture_screenshot.rs`.

| File | Use | Size |
|---|---|---|
| `packaging/msix/assets/StoreLogo.scale-*.png` | Store logo (scales 100–400%) | 50×50 to 200×200 |
| `packaging/msix/assets/Square44x44Logo.*.png` | App list & taskbar icon (scales, unplated & light-unplated targetsize) | 16×16 to 256×256 |
| `packaging/msix/assets/Square150x150Logo.scale-*.png` | Medium tile (scales 100–400%) | 150×150 to 600×600 |
| `packaging/msix/assets/Wide310x150Logo.scale-*.png` | Wide tile (scales 100–200%) | 310×150 to 620×300 |
| `media/store-logos/poster-720x1080.png` | Partner Center poster art (9:16) | 720×1080 |
| `media/store-logos/boxart-1080x1080.png` | Partner Center box art (1:1) | 1080×1080 |
| `media/store-logos/tile-300x300.png`, `tile-150x150.png`, `tile-71x71.png` | Partner Center optional Store display tiles (1:1) | 300×300, 150×150, 71×71 |

Limits checked on 2026-12-27 against Microsoft Store Partner Center conventions: description up to 10,000 characters, short description up to 100 characters, up to 20 product features (200 characters each), up to 7 search terms (40 characters each).
