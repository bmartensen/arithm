# Arithm

Compact offline calculator and 2D mathematical expression visualizer for Windows 10/11 (x64).

![Arithm 2.0](media/Arithm.png)

Open Arithm and type right away:

- `1+1` → `2`
- `sin(x)` or `g := sin(x); h := cos(x)` → interactive 2D curves with pan, zoom and crosshair
- `(sin(3t), sin(2t))` → parametric 2D curve
- `r = 1 + cos(theta)` → polar 2D curve
- `sin(x) * cos(y)` → 2D scalar field heatmap with contour lines and live `z` readout
- `x^2 + y^2 = 1` or `x^2 + y^2 <= 4` → implicit 2D curve or shaded region

Built in native Rust (`eframe`/`egui` + `egui_plot`) with a custom math parser and Windows SDK MSIX packaging. Documentation, requirements and build steps live in [.wiki](.wiki/index.md).

## Command line

After installation from the Microsoft Store, terminals, other programs and language models can use the command `arithm`:

```powershell
arithm eval -- "0.17*340"            # 57.8
arithm eval --json -- "2+3*4"        # {"schema":1,"ok":true,"kind":"scalar",…,"value":14.0,"formatted":"14",…}
arithm show -- "sin(x)*cos(y)"       # shows the plot in the Arithm window and returns at once
```

`arithm help` describes all commands, options, exit codes, the JSON format and the syntax. It is all that a language model needs to use Arithm.

## License

MIT License, see [LICENSE](LICENSE). Bundled third-party notices live in [licenses/THIRD_PARTY_NOTICES.md](licenses/THIRD_PARTY_NOTICES.md).
