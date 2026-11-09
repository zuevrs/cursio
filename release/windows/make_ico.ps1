<#
Makes release\windows\cursio.ico, the icon of cursio.exe and of cursio-launch.exe, from the product's own icon.

    powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\make_ico.ps1

The icon of a Mac (icon\AppIcon.icns, drawn by icon\make_icon.py) holds pictures of 16, 32, 64, 128 and 256 pixels that were each drawn at their own
size: those are taken out as they are, and not made again from a larger one. The two sizes that Windows asks for in between, 24 and 48, are the next
size up made smaller (32 to 24, 64 to 48). Every picture is kept as a PNG, which is what an .ico holds for any size since Windows Vista. The result is
kept in the tree next to this script and is made again only when the icon is; it needs no tool but the ones that every Windows has.
#>
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$source = Join-Path $root 'icon\AppIcon.icns'
$target = Join-Path $PSScriptRoot 'cursio.ico'

function Read-BigEndian([byte[]]$bytes, [int]$at) {
    ([int]$bytes[$at] -shl 24) -bor ([int]$bytes[$at + 1] -shl 16) -bor ([int]$bytes[$at + 2] -shl 8) -bor [int]$bytes[$at + 3]
}

# The pictures of an .icns by their four-letter kind: the bytes after the eight of the header of each.
$icns = [IO.File]::ReadAllBytes($source)
if ([Text.Encoding]::ASCII.GetString($icns, 0, 4) -ne 'icns') { throw "$source is not an icns file" }
$kinds = @{}
$at = 8
while ($at -lt $icns.Length) {
    $kind = [Text.Encoding]::ASCII.GetString($icns, $at, 4)
    $length = Read-BigEndian $icns ($at + 4)
    $kinds[$kind] = [byte[]]$icns[($at + 8)..($at + $length - 1)]
    $at += $length
}

# What an icns of 16 pixels is kept as ('ARGB', then the four planes, each packed: a byte over 127 repeats the next byte that many times less 125,
# a byte below it is that many bytes plus one, which follow).
function Unpack-Plane([byte[]]$data, [ref]$at, [int]$count) {
    $plane = New-Object byte[] $count
    $made = 0
    while ($made -lt $count) {
        $head = $data[$at.Value]; $at.Value++
        if ($head -ge 128) {
            $times = $head - 125
            $value = $data[$at.Value]; $at.Value++
            for ($i = 0; $i -lt $times -and $made -lt $count; $i++) { $plane[$made] = $value; $made++ }
        } else {
            for ($i = 0; $i -le $head -and $made -lt $count; $i++) { $plane[$made] = $data[$at.Value]; $at.Value++; $made++ }
        }
    }
    , $plane
}

function Bitmap-FromArgb([byte[]]$data, [int]$size) {
    if ([Text.Encoding]::ASCII.GetString($data, 0, 4) -ne 'ARGB') { throw 'the picture of 16 pixels is not in the form expected' }
    $at = 4
    $planes = @{}
    foreach ($name in 'A', 'R', 'G', 'B') { $planes[$name] = Unpack-Plane $data ([ref]$at) ($size * $size) }
    if ($at -ne $data.Length) { throw "the picture of $size pixels has $($data.Length - $at) bytes more than its four planes" }
    $bitmap = New-Object System.Drawing.Bitmap $size, $size, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    for ($i = 0; $i -lt $size * $size; $i++) {
        $color = [System.Drawing.Color]::FromArgb($planes['A'][$i], $planes['R'][$i], $planes['G'][$i], $planes['B'][$i])
        $bitmap.SetPixel($i % $size, [int][Math]::Floor($i / $size), $color)
    }
    $bitmap
}

function Png-Bytes([System.Drawing.Image]$image) {
    $stream = New-Object IO.MemoryStream
    $image.Save($stream, [System.Drawing.Imaging.ImageFormat]::Png)
    , $stream.ToArray()
}

function Bitmap-FromPng([byte[]]$png) {
    $stream = New-Object IO.MemoryStream (, $png)
    New-Object System.Drawing.Bitmap $stream
}

# `from` made `size` pixels wide and high, with the edges looked at as they are (no halo round the picture).
function Bitmap-Scaled([System.Drawing.Image]$from, [int]$size) {
    $bitmap = New-Object System.Drawing.Bitmap $size, $size, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $graphics.CompositingMode = [System.Drawing.Drawing2D.CompositingMode]::SourceCopy
    $attributes = New-Object System.Drawing.Imaging.ImageAttributes
    $attributes.SetWrapMode([System.Drawing.Drawing2D.WrapMode]::TileFlipXY)
    $graphics.DrawImage($from, (New-Object System.Drawing.Rectangle 0, 0, $size, $size), 0, 0, $from.Width, $from.Height, [System.Drawing.GraphicsUnit]::Pixel, $attributes)
    $graphics.Dispose()
    $bitmap
}

foreach ($kind in 'ic04', 'ic11', 'ic12', 'ic07', 'ic08') {
    if (-not $kinds.ContainsKey($kind)) { throw "$source has no picture of kind $kind" }
}
$own = @{
    16  = (Png-Bytes (Bitmap-FromArgb $kinds['ic04'] 16))
    32  = $kinds['ic11']
    64  = $kinds['ic12']
    128 = $kinds['ic07']
    256 = $kinds['ic08']
}
foreach ($size in $own.Keys) {
    $picture = Bitmap-FromPng $own[$size]
    if ($picture.Width -ne $size -or $picture.Height -ne $size) { throw "the picture kept for $size pixels is $($picture.Width) by $($picture.Height)" }
    $picture.Dispose()
}
$pictures = @{}
foreach ($size in $own.Keys) { $pictures[$size] = $own[$size] }
foreach ($pair in @(@(24, 32), @(48, 64))) {
    $from = Bitmap-FromPng $own[$pair[1]]
    $pictures[$pair[0]] = Png-Bytes (Bitmap-Scaled $from $pair[0])
    $from.Dispose()
}

# The file: the header (an icon, this many pictures), one entry for each (size, bits, length, where), then the pictures.
$sizes = $pictures.Keys | Sort-Object
$out = New-Object IO.MemoryStream
$writer = New-Object IO.BinaryWriter $out
$writer.Write([uint16]0); $writer.Write([uint16]1); $writer.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
foreach ($size in $sizes) {
    $side = if ($size -ge 256) { 0 } else { $size }
    $writer.Write([byte]$side); $writer.Write([byte]$side); $writer.Write([byte]0); $writer.Write([byte]0)
    $writer.Write([uint16]1); $writer.Write([uint16]32)
    $writer.Write([uint32]$pictures[$size].Length); $writer.Write([uint32]$offset)
    $offset += $pictures[$size].Length
}
foreach ($size in $sizes) { $writer.Write([byte[]]$pictures[$size]) }
$writer.Flush()
[IO.File]::WriteAllBytes($target, $out.ToArray())
"{0}: {1} bytes, sizes {2}" -f $target, $out.Length, ($sizes -join ', ')
