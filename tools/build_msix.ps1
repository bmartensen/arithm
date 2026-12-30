<#
.SYNOPSIS
Builds the unsigned Windows 10/11 x64 MSIX package for the Microsoft Store: .work\Arithm-<version>.msix.

.DESCRIPTION
Verifies version parity between Cargo.toml and packaging\msix\AppxManifest.xml, builds the release
binaries (unless -SkipBuild is set), indexes scaled tile assets with makepri.exe, packs an unsigned
MSIX with makeappx.exe, and writes its SHA-256 digest. Partner Center signs the package on submission.
Use -Check to verify prerequisites without changing files or building.
#>
param(
    [string]$OutputDir = '.work',
    [switch]$SkipBuild,
    [switch]$Check
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if ($env:USERPROFILE) {
    $cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
    if ((Test-Path -LiteralPath $cargoBin) -and ($env:PATH -notlike "*$cargoBin*")) {
        $env:PATH = "$cargoBin;$env:PATH"
    }
}

function Find-SdkTool([string]$name) {
    $bin = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $tool = Get-ChildItem $bin -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^10\.' } |
        Sort-Object { [version]$_.Name } -Descending |
        ForEach-Object { Join-Path $_.FullName "x64\$name" } |
        Where-Object { Test-Path -LiteralPath $_ } |
        Select-Object -First 1
    if (-not $tool) { throw "$name not found; install the Windows 10/11 SDK." }
    $tool
}

function Get-CargoVersion() {
    $raw = Get-Content (Join-Path $root 'Cargo.toml') -Raw
    $m = [regex]::Match($raw, '(?m)^version\s*=\s*"([^"]+)"')
    if (-not $m.Success) { throw 'Could not read version from Cargo.toml.' }
    $m.Groups[1].Value.Trim()
}

function Get-ManifestVersion([string]$manifestPath) {
    [xml]$xml = Get-Content -LiteralPath $manifestPath -Raw
    $xml.Package.Identity.Version
}

$cargoVersion = Get-CargoVersion
$expectedMsixVersion = "$cargoVersion.0"
$manifestPath = Join-Path $root 'packaging\msix\AppxManifest.xml'
$assetsDir = Join-Path $root 'packaging\msix\assets'

if (-not (Test-Path -LiteralPath $manifestPath)) { throw "Missing manifest: $manifestPath" }
$manifestVersion = Get-ManifestVersion $manifestPath
if ($manifestVersion -ne $expectedMsixVersion) {
    throw "Version mismatch: Cargo.toml has '$cargoVersion' (expects '$expectedMsixVersion'), AppxManifest.xml has '$manifestVersion'."
}

$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo) { throw 'cargo not found on PATH.' }
$makepri = Find-SdkTool 'makepri.exe'
$makeappx = Find-SdkTool 'makeappx.exe'

$assetFiles = Get-ChildItem $assetsDir -Filter '*.png' -ErrorAction SilentlyContinue
if (-not $assetFiles -or $assetFiles.Count -eq 0) {
    throw "No PNG assets found in $assetsDir. Run .\tools\generate_msix_assets.ps1 first."
}

if ($Check) {
    Write-Output "cargo: $($cargo.Source)"
    Write-Output "makepri: $makepri"
    Write-Output "makeappx: $makeappx"
    Write-Output "version: $cargoVersion (MSIX $manifestVersion)"
    Write-Output "assets: $($assetFiles.Count) PNG files"
    exit 0
}

if (-not $SkipBuild) {
    & cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed ($LASTEXITCODE)." }
}

# The window and the command line, both named in the manifest.
$exes = 'arithm-app.exe', 'arithm.exe' | ForEach-Object { Join-Path $root "target\release\$_" }
foreach ($exe in $exes) {
    if (-not (Test-Path -LiteralPath $exe)) { throw "Release binary not found: $exe" }
}

$outDir = if ([IO.Path]::IsPathRooted($OutputDir)) { $OutputDir } else { Join-Path $root $OutputDir }
$work = Join-Path $outDir 'msix-stage'
$layout = Join-Path $work 'layout'
$priRoot = Join-Path $work 'pri'
if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
New-Item -ItemType Directory -Force $layout, (Join-Path $priRoot 'Assets') | Out-Null

Copy-Item -LiteralPath $exes -Destination $layout
Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination (Join-Path $layout 'LICENSE')
Copy-Item -LiteralPath (Join-Path $root 'licenses\THIRD_PARTY_NOTICES.md') -Destination (Join-Path $layout 'THIRD_PARTY_NOTICES.md')
Copy-Item -LiteralPath $manifestPath -Destination (Join-Path $layout 'AppxManifest.xml')
Copy-Item -LiteralPath $manifestPath -Destination (Join-Path $priRoot 'AppxManifest.xml')
Copy-Item -Path (Join-Path $assetsDir '*.png') -Destination (Join-Path $priRoot 'Assets')
Copy-Item -LiteralPath (Join-Path $priRoot 'Assets') -Destination $layout -Recurse

$priConfigPath = Join-Path $work 'priconfig.xml'
& $makepri createconfig /cf $priConfigPath /dq en-US /pv 10.0.0 /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw "makepri createconfig failed ($LASTEXITCODE)." }
[xml]$priConfig = Get-Content -LiteralPath $priConfigPath -Raw
$priConfig.resources.packaging | ForEach-Object { [void]$_.ParentNode.RemoveChild($_) }
$priConfig.Save($priConfigPath)

& $makepri new /pr $priRoot /cf $priConfigPath /mn (Join-Path $priRoot 'AppxManifest.xml') /of (Join-Path $layout 'resources.pri') /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw "makepri new failed ($LASTEXITCODE)." }

$target = Join-Path $outDir "Arithm-$cargoVersion.msix"
& $makeappx pack /d $layout /p $target /o /h SHA256 | Out-Null
if ($LASTEXITCODE -ne 0) { throw "makeappx pack failed ($LASTEXITCODE)." }

$hash = (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -LiteralPath "$target.sha256" -Value "$hash *$(Split-Path $target -Leaf)" -Encoding ascii
$sizeMb = [Math]::Round((Get-Item -LiteralPath $target).Length / 1MB, 2)
Write-Output "MSIX $manifestVersion -> $target ($sizeMb MB)"
Write-Output "SHA-256 $hash"
