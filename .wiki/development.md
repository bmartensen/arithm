---
type: Runbook
title: Development
description: Setup, checks, release and publish runbooks.
---

# Development

Project runbooks for setup, checks, releases and publishing of Arithm 2.0. Rules for branches, releases and verification are in [repository rules](repository-rules.md). The `ticket`, `wrap` and `release` skills read the sections below directly.

## Setup

Arithm 2.0 builds on Windows x64. Check what is installed first; install missing tools only on explicit request.

| Tool | Requirement | Purpose |
|---|---|---|
| Rust toolchain 1.101+ (`rustup`, stable MSVC) | `%USERPROFILE%\.cargo\bin` on user `PATH`, `x86_64-pc-windows-msvc` target, `rustfmt`, `clippy` | Building, formatting, linting and testing Arithm |
| Visual Studio 2022+ Build Tools (*Desktop development with C++*) | MSVC linker and Windows 10/11 SDK | Linking native Rust binaries and running MSIX tools |
| Windows SDK MSIX tools | `makeappx.exe`, `makepri.exe` (included with Windows SDK) | Creating the unsigned Microsoft Store MSIX package |
| Git & GitHub CLI (`gh`) | on `PATH` | Version control, issues and release PRs |

Verify MSIX and build prerequisites without modifying files:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\build_msix.ps1 -Check
```

A fresh checkout or Git worktree needs no extra files; Cargo builds into its own `target/`.

## Checks

Run before committing (`wrap`) and before cutting a release (`release`):

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

`cargo test` covers the math lexer/parser, AST evaluation, mode detection, numerical sampling, asymptote splitting, marching-squares contour extraction, 2D field/implicit rendering, DE/EN localization completeness, persistence helpers and the command line, including the real `arithm.exe` (`tests/command_line.rs`). Build outputs stay in ignored `target/` and `.work/`.

The build produces two programs that belong in the same folder: `arithm-app.exe` (`src/main.rs`), the window, which `cargo run` starts, and `arithm.exe` (`src/bin/arithm.rs`), the command line.

`src/cli/help.txt` is the text of `arithm help`. Tests compare its functions, constants and error codes with the code and run its examples, so a change to one needs the other.

To test the app execution alias with an installed package, build the MSIX, change `Identity/Name` in a copy of `.work/msix-stage/layout/AppxManifest.xml` so that the installed Store version stays untouched, and register the folder with `Add-AppxPackage -Register` (needs Windows developer mode). Afterwards remove it with `Remove-AppxPackage`.

To regenerate `media/Arithm.ico` and MSIX Store logo and tile PNG assets from `media/Arithm.svg`:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\generate_msix_assets.ps1
```

To regenerate the framed README screenshot (`media/Arithm.png`):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\generate_readme_screenshot.ps1
```

To regenerate the complete third-party license inventory (`licenses/THIRD_PARTY_NOTICES.md`) from `Cargo.toml` / `Cargo.lock` after dependency updates:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\generate_notices.ps1
```

`.cargo/config.toml` enables static MSVC CRT linking (`+crt-static`) so both programs depend only on built-in Windows 10/11 system DLLs with no external Visual C++ Redistributable or Rust runtime required. `tools/build_msix.ps1` also copies `LICENSE` and `licenses/THIRD_PARTY_NOTICES.md` into the MSIX root alongside them.

## Release

Steps run on `develop` by `release` before opening `Release <version>` (version bump, artifact build, release verification — **no external uploads**):

1. Raise the version together in `Cargo.toml` (`<major>.<minor>.<patch>`) and `packaging/msix/AppxManifest.xml` (`<major>.<minor>.<patch>.0`), and update `CHANGELOG.md`, [current work](current-work.md) and *What's new* in [Microsoft Store](microsoft-store.md).
2. Run [Checks](#checks).
3. Build the unsigned Store MSIX into `.work/Arithm-<version>.msix`:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\build_msix.ps1
   ```

4. Complete [publication checks](publication-checks.md) (`gitleaks git --redact .` and `gitleaks dir --redact .`).

## Publish

Targets that `release` offers after tagging `v<version>` (each needs explicit confirmation):

### `microsoft-store` (manual checklist)
- **Artifacts & metadata:** Unsigned Store MSIX built from the tagged merge commit (`.work/Arithm-<version>.msix`) and listing texts in [Microsoft Store](microsoft-store.md).
- **Steps:**
  1. Check out the tagged merge commit and run `.\tools\build_msix.ps1`.
  2. Submit the unsigned MSIX in Partner Center with the `en-US` and `de-DE` texts and screenshots documented in [Microsoft Store](microsoft-store.md). Partner Center signs the package on submission.
- **Post-publish check:** Verify certification and live Store listing at `https://apps.microsoft.com/detail/9PNBHZ0CLSXR`.
