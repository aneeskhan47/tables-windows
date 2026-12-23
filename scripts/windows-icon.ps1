# Makes assets/windows/icon.ico from assets/icon.png. Run it when the icon changes.
#
# A Mac icon has a wide margin that Windows icons don't, so most of it is cut off here. Sizes under
# 256 are bitmaps, which windows and the taskbar load without decoding.
Add-Type -AssemblyName System.Drawing
$root = Split-Path $PSScriptRoot
$source = [Drawing.Image]::FromFile("$root\assets\icon.png")
$margin = [int]($source.Width * 0.08)
$crop = [Drawing.Rectangle]::new($margin, $margin, $source.Width - 2 * $margin, $source.Height - 2 * $margin)

$images = foreach ($size in 16, 20, 24, 32, 40, 48, 64, 128, 256) {
    # Halving as far as it goes keeps the lines clean at small sizes.
    $from = $source; $area = $crop; $step = $crop.Width
    do {
        $step = [Math]::Max([int]($step / 2), $size)
        $to = [Drawing.Bitmap]::new($step, $step, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $g = [Drawing.Graphics]::FromImage($to)
        $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'; $g.CompositingMode = 'SourceCopy'
        $edge = [Drawing.Imaging.ImageAttributes]::new(); $edge.SetWrapMode('TileFlipXY')
        $g.DrawImage($from, [Drawing.Rectangle]::new(0, 0, $step, $step), $area.X, $area.Y, $area.Width, $area.Height, 'Pixel', $edge)
        $g.Dispose()
        $from = $to; $area = [Drawing.Rectangle]::new(0, 0, $step, $step)
    } while ($step -gt $size)

    $out = [IO.MemoryStream]::new()
    if ($size -eq 256) {
        $to.Save($out, [Drawing.Imaging.ImageFormat]::Png)
    } else {
        # A bitmap header of twice the height, the rows from the bottom up, then an empty mask.
        $w = [IO.BinaryWriter]::new($out)
        $w.Write([int]40); $w.Write([int]$size); $w.Write([int](2 * $size)); $w.Write([int16]1); $w.Write([int16]32)
        foreach ($_ in 1..6) { $w.Write([int]0) }
        for ($y = $size - 1; $y -ge 0; $y--) {
            for ($x = 0; $x -lt $size; $x++) { $w.Write($to.GetPixel($x, $y).ToArgb()) }
        }
        $w.Write([byte[]]::new([int][Math]::Ceiling($size / 32) * 4 * $size))
    }
    [pscustomobject]@{ Size = $size; Bytes = $out.ToArray() }
}

$ico = [IO.BinaryWriter]::new([IO.File]::Create("$root\assets\windows\icon.ico"))
$ico.Write([int16]0); $ico.Write([int16]1); $ico.Write([int16]$images.Count)
$at = 6 + 16 * $images.Count
foreach ($i in $images) {
    $ico.Write([byte]($i.Size % 256)); $ico.Write([byte]($i.Size % 256)); $ico.Write([int16]0)
    $ico.Write([int16]1); $ico.Write([int16]32); $ico.Write([int]$i.Bytes.Length); $ico.Write([int]$at)
    $at += $i.Bytes.Length
}
foreach ($i in $images) { $ico.Write([byte[]]$i.Bytes) }
$ico.Close()
