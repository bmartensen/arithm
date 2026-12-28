<#
.SYNOPSIS
Generates the framed README screenshot (media\Arithm.png) showing the full Arithm Windows 11
window over a branded Arithm gradient backdrop.

.DESCRIPTION
Captures the live Arithm UI at native 1:1 pixels via examples\capture_screenshot.rs (unless
-ClientImage is supplied), composes an authentic Windows 11 Light-mode titlebar with Arithm's
app icon and caption controls, applies rounded window corners and a soft layered drop shadow,
and places the window over an Arithm-branded deep blue/emerald backdrop with a subtle dot grid.
#>
[CmdletBinding()]
param(
    [string]$OutputPath = 'media\Arithm.png',
    [string]$ClientImage,
    [string]$Expression = 'a = 0.12; f := exp(-a*x^2)*cos(3x); g := exp(-a*x^2)',
    [ValidateSet('light', 'dark')]
    [string]$Theme = 'light',
    [ValidateSet('en', 'de')]
    [string]$Language = 'en',
    [int]$CanvasWidth = 1200,
    [int]$CanvasHeight = 675,
    [int]$ClientWidth = 860,
    [int]$ClientHeight = 540
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if ($env:USERPROFILE) {
    $cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
    if ((Test-Path -LiteralPath $cargoBin) -and ($env:PATH -notlike "*$cargoBin*")) {
        $env:PATH = "$cargoBin;$env:PATH"
    }
}

function Set-HighQualityGraphics {
    param([System.Drawing.Graphics]$Graphics)
    $Graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $Graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $Graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $Graphics.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
    $Graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
}

function New-RoundedRectPath {
    param([float]$X, [float]$Y, [float]$W, [float]$H, [float]$R)
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = $R * 2.0
    $p.AddArc($X, $Y, $d, $d, 180, 90)
    $p.AddArc($X + $W - $d, $Y, $d, $d, 270, 90)
    $p.AddArc($X + $W - $d, $Y + $H - $d, $d, $d, 0, 90)
    $p.AddArc($X, $Y + $H - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    return $p
}

function Draw-ArithmBackdrop {
    param([System.Drawing.Graphics]$Graphics, [int]$W, [int]$H)

    # 1. Deep ocean-blue to midnight-slate diagonal gradient matching Arithm's palette
    $bg = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
        (New-Object System.Drawing.PointF(0, 0)),
        (New-Object System.Drawing.PointF($W, $H)),
        [System.Drawing.Color]::FromArgb(255, 11, 70, 122),
        [System.Drawing.Color]::FromArgb(255, 9, 20, 36)
    )
    $blend = New-Object System.Drawing.Drawing2D.ColorBlend(3)
    $blend.Colors = @(
        [System.Drawing.Color]::FromArgb(255, 12, 74, 128),  # deep Arithm blue
        [System.Drawing.Color]::FromArgb(255, 11, 39, 70),   # ocean navy
        [System.Drawing.Color]::FromArgb(255, 9, 20, 36)     # midnight slate
    )
    $blend.Positions = @(0.0, 0.55, 1.0)
    $bg.InterpolationColors = $blend
    $Graphics.FillRectangle($bg, 0, 0, $W, $H)
    $bg.Dispose()

    # 2. Top-left luminous Arithm-blue ambient glow orb
    $orb1 = New-Object System.Drawing.Drawing2D.GraphicsPath
    $orb1.AddEllipse([float](-$W * 0.16), [float](-$H * 0.26), [float]($W * 0.86), [float]($H * 1.18))
    $orb1Brush = New-Object System.Drawing.Drawing2D.PathGradientBrush($orb1)
    $orb1Brush.CenterColor = [System.Drawing.Color]::FromArgb(92, 0, 150, 236)
    $orb1Brush.SurroundColors = @([System.Drawing.Color]::FromArgb(0, 0, 150, 236))
    $Graphics.FillPath($orb1Brush, $orb1)
    $orb1Brush.Dispose()
    $orb1.Dispose()

    # 3. Bottom-right subtle Arithm-green/teal ambient glow orb
    $orb2 = New-Object System.Drawing.Drawing2D.GraphicsPath
    $orb2.AddEllipse([float]($W * 0.44), [float]($H * 0.18), [float]($W * 0.78), [float]($H * 1.04))
    $orb2Brush = New-Object System.Drawing.Drawing2D.PathGradientBrush($orb2)
    $orb2Brush.CenterColor = [System.Drawing.Color]::FromArgb(62, 78, 178, 108)
    $orb2Brush.SurroundColors = @([System.Drawing.Color]::FromArgb(0, 78, 178, 108))
    $Graphics.FillPath($orb2Brush, $orb2)
    $orb2Brush.Dispose()
    $orb2.Dispose()

    # 4. Subtle coordinate dot grid (scaled proportionally to canvas width)
    $dotBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(20, 198, 232, 255))
    $step = [int][Math]::Max(36, [Math]::Round($W / 30.0))
    $dotSize = [float][Math]::Max(2.0, [Math]::Round($W / 600.0, 1))
    for ($gx = $step; $gx -lt $W; $gx += $step) {
        for ($gy = $step; $gy -lt $H; $gy += $step) {
            $Graphics.FillEllipse($dotBrush, [float]$gx, [float]$gy, $dotSize, $dotSize)
        }
    }
    $dotBrush.Dispose()
}

function Draw-WindowShadow {
    param(
        [System.Drawing.Graphics]$Graphics,
        [float]$X,
        [float]$Y,
        [float]$W,
        [float]$H,
        [float]$R
    )

    # Multi-layered soft ambient + downward elevation shadow
    $layers = 22
    for ($i = $layers; $i -ge 1; $i--) {
        $t = $i / [double]$layers
        $spread = [float]($i * 1.65)
        $yOffset = [float](2.0 + ($i * 0.72))
        $alpha = [int][Math]::Round(11.0 * [Math]::Pow(1.0 - $t, 1.55) + 1.5)
        if ($alpha -lt 1) { $alpha = 1 }
        $path = New-RoundedRectPath -X ($X - $spread) -Y ($Y - $spread * 0.55 + $yOffset) -W ($W + $spread * 2.0) -H ($H + $spread * 1.65) -R ($R + $spread * 0.55)
        $brush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb($alpha, 2, 8, 18))
        $Graphics.FillPath($brush, $path)
        $brush.Dispose()
        $path.Dispose()
    }
}

$tempClientPath = $null
if (-not $ClientImage) {
    $workDir = Join-Path $root '.work'
    New-Item -ItemType Directory -Force -Path $workDir | Out-Null
    $tempClientPath = Join-Path $workDir 'readme-client.png'
    & cargo run --example capture_screenshot -- $tempClientPath $Expression $Theme $Language 'true' $ClientWidth $ClientHeight
    if ($LASTEXITCODE -ne 0) {
        throw "capture_screenshot failed ($LASTEXITCODE)."
    }
    $ClientImage = $tempClientPath
}

$resolvedClient = (Resolve-Path -LiteralPath $ClientImage).Path
$iconPath = Join-Path $root 'packaging\msix\assets\Square44x44Logo.targetsize-48_altform-unplated.png'
if (-not (Test-Path -LiteralPath $iconPath)) {
    throw "Missing app icon asset: $iconPath. Run .\tools\generate_msix_assets.ps1 first."
}

$resolvedOutput = if ([IO.Path]::IsPathRooted($OutputPath)) { $OutputPath } else { Join-Path $root $OutputPath }
$outParent = Split-Path -Parent $resolvedOutput
if ($outParent) {
    New-Item -ItemType Directory -Force -Path $outParent | Out-Null
}

$clientBmp = [System.Drawing.Bitmap]::FromFile($resolvedClient)
$iconBmp = [System.Drawing.Bitmap]::FromFile($iconPath)
$canvas = New-Object System.Drawing.Bitmap($CanvasWidth, $CanvasHeight, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$g = [System.Drawing.Graphics]::FromImage($canvas)

try {
    Set-HighQualityGraphics $g
    Draw-ArithmBackdrop -Graphics $g -W $CanvasWidth -H $CanvasHeight

    $isDark = ($Theme -eq 'dark')
    $titleBarHeight = 34
    $cornerRadius = 10.0

    $winW = $clientBmp.Width
    $winH = $clientBmp.Height + $titleBarHeight
    $winX = [int][Math]::Floor(($CanvasWidth - $winW) / 2.0)
    $winY = [int][Math]::Floor(($CanvasHeight - $winH) / 2.0)

    # Soft elevation shadow behind the window
    Draw-WindowShadow -Graphics $g -X $winX -Y $winY -W $winW -H $winH -R $cornerRadius

    # Clip to rounded Windows 11 window silhouette
    $windowPath = New-RoundedRectPath -X $winX -Y $winY -W $winW -H $winH -R $cornerRadius
    $savedState = $g.Save()
    $g.SetClip($windowPath)

    # Titlebar background
    $titleBgColor = if ($isDark) {
        [System.Drawing.Color]::FromArgb(255, 32, 35, 42)
    } else {
        [System.Drawing.Color]::FromArgb(255, 255, 255, 255)
    }
    $titleBgBrush = New-Object System.Drawing.SolidBrush($titleBgColor)
    $g.FillRectangle($titleBgBrush, $winX, $winY, $winW, $titleBarHeight)
    $titleBgBrush.Dispose()

    # Subtle 1px divider between titlebar and client area
    $dividerColor = if ($isDark) {
        [System.Drawing.Color]::FromArgb(255, 48, 52, 62)
    } else {
        [System.Drawing.Color]::FromArgb(255, 232, 236, 243)
    }
    $dividerPen = New-Object System.Drawing.Pen($dividerColor, 1.0)
    $g.DrawLine($dividerPen, $winX, ($winY + $titleBarHeight - 0.5), ($winX + $winW), ($winY + $titleBarHeight - 0.5))
    $dividerPen.Dispose()

    # App icon in top-left of titlebar
    $iconSize = 18
    $iconX = $winX + 12
    $iconY = $winY + [int][Math]::Floor(($titleBarHeight - $iconSize) / 2.0)
    $g.DrawImage($iconBmp, (New-Object System.Drawing.Rectangle($iconX, $iconY, $iconSize, $iconSize)))

    # Window title text ("Arithm")
    $titleTextColor = if ($isDark) {
        [System.Drawing.Color]::FromArgb(255, 232, 236, 244)
    } else {
        [System.Drawing.Color]::FromArgb(255, 28, 34, 44)
    }
    $titleFont = New-Object System.Drawing.Font('Segoe UI', 12, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
    $titleTextBrush = New-Object System.Drawing.SolidBrush($titleTextColor)
    $sf = [System.Drawing.StringFormat]::GenericTypographic.Clone()
    $sf.Alignment = [System.Drawing.StringAlignment]::Near
    $sf.LineAlignment = [System.Drawing.StringAlignment]::Center
    $g.DrawString('Arithm', $titleFont, $titleTextBrush, (New-Object System.Drawing.RectangleF(($iconX + $iconSize + 9), $winY, 200, ($titleBarHeight - 1))), $sf)
    $sf.Dispose()
    $titleTextBrush.Dispose()
    $titleFont.Dispose()

    # Native-style Windows 11 caption glyphs (Minimize, Maximize, Close)
    $glyphColor = if ($isDark) {
        [System.Drawing.Color]::FromArgb(255, 214, 220, 230)
    } else {
        [System.Drawing.Color]::FromArgb(255, 58, 66, 78)
    }
    $slotW = 46
    $cy = $winY + ($titleBarHeight / 2.0)

    # Pixel-aligned thin pen for Minimize and Maximize
    $savedSmoothing = $g.SmoothingMode
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::None
    $sharpPen = New-Object System.Drawing.Pen($glyphColor, 1.0)

    $minCx = [int][Math]::Round($winX + $winW - ($slotW * 2.5))
    $minY = [int][Math]::Round($cy)
    $g.DrawLine($sharpPen, ($minCx - 5), $minY, ($minCx + 5), $minY)

    $maxCx = [int][Math]::Round($winX + $winW - ($slotW * 1.5))
    $maxY = [int][Math]::Round($cy)
    $g.DrawRectangle($sharpPen, ($maxCx - 5), ($maxY - 5), 9, 9)

    $sharpPen.Dispose()
    $g.SmoothingMode = $savedSmoothing

    # Anti-aliased pen for Close (X)
    $closePen = New-Object System.Drawing.Pen($glyphColor, 1.1)
    $closeCx = $winX + $winW - ($slotW * 0.5)
    $g.DrawLine($closePen, ($closeCx - 4.5), ($cy - 4.5), ($closeCx + 4.5), ($cy + 4.5))
    $g.DrawLine($closePen, ($closeCx + 4.5), ($cy - 4.5), ($closeCx - 4.5), ($cy + 4.5))
    $closePen.Dispose()

    # Draw client screenshot at exact 1:1 native pixels below titlebar
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half
    $g.DrawImage($clientBmp, (New-Object System.Drawing.Rectangle($winX, ($winY + $titleBarHeight), $clientBmp.Width, $clientBmp.Height)))

    $g.Restore($savedState)
    Set-HighQualityGraphics $g

    # Crisp subtle outer window border
    $rimColor = if ($isDark) {
        [System.Drawing.Color]::FromArgb(72, 255, 255, 255)
    } else {
        [System.Drawing.Color]::FromArgb(95, 255, 255, 255)
    }
    $rimPen = New-Object System.Drawing.Pen($rimColor, 1.0)
    $g.DrawPath($rimPen, $windowPath)
    $rimPen.Dispose()
    $windowPath.Dispose()

    $canvas.Save($resolvedOutput, [System.Drawing.Imaging.ImageFormat]::Png)
    Write-Output "Wrote framed README screenshot: $resolvedOutput (${CanvasWidth}x${CanvasHeight})"
} finally {
    $g.Dispose()
    $canvas.Dispose()
    $iconBmp.Dispose()
    $clientBmp.Dispose()
}
