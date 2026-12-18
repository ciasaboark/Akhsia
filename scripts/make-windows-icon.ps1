# Builds packaging\icons\akhsia.ico, the icon of Akhsia.exe, of the installer and of the Start menu shortcut, from the
# application's PNG icons in resources\icons. Run it again after the artwork changes, and commit the result.
#
# The small sizes are stored as the classic bitmap form that every tool reads, NSIS included; the 256 pixel size is
# stored as a PNG, as Windows itself does, to keep the file small.
#
#   Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass
#   .\scripts\make-windows-icon.ps1

param([string]$Output = "packaging\icons\akhsia.ico")

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Set-Location (Join-Path $PSScriptRoot "..")

# Windows picks the size that is nearest to what it needs: 16, 20, 24 and 32 pixels for small icons at 100%, 125% and
# 150% of the screen's scale, 32, 40 and 48 for the normal ones, and so on. A size that is missing is made from a
# neighbour, which looks soft, so the sizes that Windows asks for are all here. The application's own PNG icons do not
# have every one of them, so those are made from the largest, with a good filter.
$sizes = 16, 20, 24, 32, 40, 48, 64, 96, 256
$largest = [System.Drawing.Bitmap]::FromFile((Resolve-Path "resources\icons\256x256\apps\com.akhsia.desktop.png"))
$images = @()
foreach ($size in $sizes) {
    $path = "resources\icons\${size}x${size}\apps\com.akhsia.desktop.png"
    if ($size -eq 256) {
        $data = [System.IO.File]::ReadAllBytes((Resolve-Path $path))
    } else {
        if (Test-Path $path) {
            $bitmap = [System.Drawing.Bitmap]::FromFile((Resolve-Path $path))
        } else {
            $bitmap = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
            $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
            $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
            $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
            $graphics.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
            $graphics.DrawImage($largest, 0, 0, $size, $size)
            $graphics.Dispose()
        }
        try {
            if ($bitmap.Width -ne $size -or $bitmap.Height -ne $size) { throw "$path is not ${size}x${size}" }
            $stream = New-Object System.IO.MemoryStream
            $writer = New-Object System.IO.BinaryWriter($stream)
            # The header of the bitmap; its height counts the mask as well as the picture.
            $writer.Write([uint32]40); $writer.Write([int32]$size); $writer.Write([int32]($size * 2))
            $writer.Write([uint16]1); $writer.Write([uint16]32); $writer.Write([uint32]0)
            $maskRow = [int]([math]::Ceiling($size / 32.0) * 4)
            $writer.Write([uint32]($size * $size * 4 + $maskRow * $size))
            $writer.Write([int32]0); $writer.Write([int32]0); $writer.Write([uint32]0); $writer.Write([uint32]0)
            # The pixels, bottom row first, blue green red alpha.
            for ($y = $size - 1; $y -ge 0; $y--) {
                for ($x = 0; $x -lt $size; $x++) {
                    $pixel = $bitmap.GetPixel($x, $y)
                    $writer.Write([byte[]]@($pixel.B, $pixel.G, $pixel.R, $pixel.A))
                }
            }
            # The mask, which the alpha channel makes unnecessary.
            $writer.Write([byte[]]::new($maskRow * $size))
            $writer.Flush()
            $data = $stream.ToArray()
        } finally {
            $bitmap.Dispose()
        }
    }
    $images += , @{ Size = $size; Data = $data }
}

$stream = New-Object System.IO.MemoryStream
$writer = New-Object System.IO.BinaryWriter($stream)
$writer.Write([uint16]0); $writer.Write([uint16]1); $writer.Write([uint16]$images.Count)
$offset = 6 + 16 * $images.Count
foreach ($image in $images) {
    $side = if ($image.Size -ge 256) { 0 } else { $image.Size }
    $writer.Write([byte]$side); $writer.Write([byte]$side); $writer.Write([byte]0); $writer.Write([byte]0)
    $writer.Write([uint16]1); $writer.Write([uint16]32)
    $writer.Write([uint32]$image.Data.Length); $writer.Write([uint32]$offset)
    $offset += $image.Data.Length
}
foreach ($image in $images) { $writer.Write($image.Data) }
$writer.Flush()
[System.IO.File]::WriteAllBytes((Join-Path (Get-Location) $Output), $stream.ToArray())
Write-Host "Wrote $Output with sizes $($sizes -join ', ')"
