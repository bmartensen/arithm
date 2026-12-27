<#
.SYNOPSIS
Generates media\Arithm.ico and Windows Store / MSIX PNG tile assets from media\Arithm.svg.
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

& cargo run --example render_icons
if ($LASTEXITCODE -ne 0) { throw "render_icons failed ($LASTEXITCODE)." }
