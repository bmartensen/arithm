<#
.SYNOPSIS
Generates licenses\THIRD_PARTY_NOTICES.md from cargo metadata for all Windows x64 runtime crates,
including full verbatim license texts (MIT, Apache-2.0, Unicode-3.0, Zlib, ISC, BSL-1.0, OFL-1.1,
Ubuntu Font Licence 1.0) extracted directly from the bundled crates.
#>
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if ($env:USERPROFILE) {
    $cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
    if ((Test-Path -LiteralPath $cargoBin) -and ($env:PATH -notlike "*$cargoBin*")) {
        $env:PATH = "$cargoBin;$env:PATH"
    }
}

$meta = cargo metadata --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
$rootId = ($meta.packages | Where-Object { $_.name -eq 'arithm' }).id
$nodes = @{}
foreach ($n in $meta.resolve.nodes) { $nodes[$n.id] = $n }

$visited = New-Object 'System.Collections.Generic.HashSet[string]'
$queue = New-Object 'System.Collections.Generic.Queue[string]'
$queue.Enqueue($rootId)
while ($queue.Count -gt 0) {
    $cur = $queue.Dequeue()
    if (-not $visited.Add($cur)) { continue }
    foreach ($dep in $nodes[$cur].deps) {
        if (@($dep.dep_kinds | Where-Object { $null -eq $_.kind }).Count -gt 0) {
            $queue.Enqueue($dep.pkg)
        }
    }
}

$pkgs = $meta.packages |
    Where-Object { $visited.Contains($_.id) -and $_.id -ne $rootId } |
    Sort-Object name, version

function Find-LicenseText([string[]]$cratePatterns, [string[]]$filePatterns) {
    foreach ($cp in $cratePatterns) {
        $matchPkg = $pkgs | Where-Object { $_.name -like $cp } | Select-Object -First 1
        if (-not $matchPkg) { continue }
        $dir = Split-Path -Parent $matchPkg.manifest_path
        foreach ($fp in $filePatterns) {
            $found = Get-ChildItem -Path $dir -Recurse -Depth 2 -Filter $fp -ErrorAction SilentlyContinue | Select-Object -First 1
            if ($found) {
                return (Get-Content -LiteralPath $found.FullName -Raw -Encoding UTF8).Trim()
            }
        }
    }
    $null
}

$sb = New-Object System.Text.StringBuilder
[void]$sb.AppendLine('# Third-Party Notices')
[void]$sb.AppendLine('')
[void]$sb.AppendLine('Arithm 2.0 is licensed under the MIT License (see LICENSE).')
[void]$sb.AppendLine('The compiled Windows x64 application statically links the following third-party Rust crates and bundled fallback fonts. Dual-licensed crates (including Apache-2.0 OR GPL-2.0-only) are used under their permissive MIT or Apache-2.0 license terms.')
[void]$sb.AppendLine('')
[void]$sb.AppendLine('## Bundled Windows x64 Runtime Crates')
[void]$sb.AppendLine('')
[void]$sb.AppendLine('| Crate | Version | License | Upstream |')
[void]$sb.AppendLine('|---|---|---|---|')

foreach ($p in $pkgs) {
    $lic = if ($p.license) { $p.license } else { 'See crate' }
    $url = if ($p.repository) { $p.repository } elseif ($p.homepage) { $p.homepage } else { "https://crates.io/crates/$($p.name)" }
    [void]$sb.AppendLine("| ``$($p.name)`` | $($p.version) | $lic | $url |")
}

[void]$sb.AppendLine('')
[void]$sb.AppendLine('## Bundled Fallback Fonts (egui default_fonts)')
[void]$sb.AppendLine('')
[void]$sb.AppendLine('- Ubuntu-Light — Ubuntu Font Licence 1.0 (https://ubuntu.com/legal/font-licence)')
[void]$sb.AppendLine('- Hack — MIT License / Bitstream Vera License (https://github.com/source-foundry/Hack)')
[void]$sb.AppendLine('- Noto Emoji / emoji-icon-font — SIL Open Font License 1.1 / Apache-2.0')
[void]$sb.AppendLine('')
[void]$sb.AppendLine('## Development / Build-Time Only (Not Bundled in arithm.exe)')
[void]$sb.AppendLine('')
[void]$sb.AppendLine('- winresource (MIT) — Windows icon and version resource embedding at build time')
[void]$sb.AppendLine('- resvg (MIT OR Apache-2.0) — SVG-to-ICO/PNG asset rendering at development time')
[void]$sb.AppendLine('')
[void]$sb.AppendLine('---')
[void]$sb.AppendLine('')
[void]$sb.AppendLine('## Full License Texts')

$sections = @(
    @{ Title = 'MIT License'; Crates = @('eframe', 'egui', 'serde'); Files = @('LICENSE-MIT*', 'LICENSE*') },
    @{ Title = 'Apache License 2.0'; Crates = @('eframe', 'egui', 'wgpu', 'serde'); Files = @('LICENSE-APACHE*') },
    @{ Title = 'Unicode License v3 (Unicode-3.0)'; Crates = @('icu_locale_core', 'icu_provider', 'tinystr'); Files = @('LICENSE*') },
    @{ Title = 'Zlib License'; Crates = @('bytemuck', 'miniz_oxide', 'adler2'); Files = @('LICENSE-ZLIB*', 'LICENSE*') },
    @{ Title = 'ISC License'; Crates = @('libloading'); Files = @('LICENSE*') },
    @{ Title = 'Boost Software License 1.0 (BSL-1.0)'; Crates = @('clipboard-win', 'error-code'); Files = @('LICENSE*') }
)

foreach ($sec in $sections) {
    $text = Find-LicenseText $sec.Crates $sec.Files
    if ($text) {
        [void]$sb.AppendLine('')
        [void]$sb.AppendLine("### $($sec.Title)")
        [void]$sb.AppendLine('')
        [void]$sb.AppendLine($text)
    }
}

# Specifically include all font license files from epaint_default_fonts
$fontPkg = $pkgs | Where-Object { $_.name -eq 'epaint_default_fonts' } | Select-Object -First 1
if ($fontPkg) {
    $fontDir = Split-Path -Parent $fontPkg.manifest_path
    $fontLicFiles = Get-ChildItem -Path $fontDir -Recurse -File | Where-Object { $_.Name -match 'LICEN[CS]E|OFL|COPYRIGHT|UBUNTU|HACK' -and $_.Extension -in @('.txt', '.md', '') } | Sort-Object FullName
    foreach ($f in $fontLicFiles) {
        $rel = $f.FullName.Substring($fontDir.Length + 1).Replace('\', '/')
        [void]$sb.AppendLine('')
        [void]$sb.AppendLine("### epaint_default_fonts: $rel")
        [void]$sb.AppendLine('')
        [void]$sb.AppendLine((Get-Content -LiteralPath $f.FullName -Raw -Encoding UTF8).Trim())
    }
}

$outPath = Join-Path $root 'licenses\THIRD_PARTY_NOTICES.md'
$utf8 = New-Object Text.UTF8Encoding $false
[IO.File]::WriteAllText($outPath, $sb.ToString(), $utf8)
Write-Output "Generated $outPath ($($pkgs.Count) Windows x64 runtime crates)"
