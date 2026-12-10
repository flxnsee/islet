# Draws the installer's pictures: turns every .svg here into the .bmp the
# installer needs, with Microsoft Edge. 256 colours keep the installer small.

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationCore, WindowsBase
Add-Type -ReferencedAssemblies PresentationCore, WindowsBase, System.Xaml -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows.Media;
using System.Windows.Media.Imaging;

public static class IsletArt {
    // Reduces a picture to 256 colours without dots: half are its most common
    // ones, the rest spread over what is left, and each pixel gets the nearest.
    public static BitmapSource Reduce(BitmapSource source) {
        var picture = new FormatConvertedBitmap(source, PixelFormats.Bgr32, null, 0);
        int width = picture.PixelWidth, height = picture.PixelHeight;
        var pixels = new int[width * height];
        picture.CopyPixels(pixels, width * 4, 0);
        for (int i = 0; i < pixels.Length; i++) pixels[i] &= 0xFFFFFF;
        var colors = pixels.GroupBy(c => c).OrderByDescending(g => g.Count())
            .ThenBy(g => g.Key).Select(g => g.Key).Take(128).ToList();
        foreach (var c in new BitmapPalette(picture, 256).Colors) {
            int rgb = c.R << 16 | c.G << 8 | c.B;
            if (colors.Count < 256 && !colors.Contains(rgb)) colors.Add(rgb);
        }
        var nearest = new Dictionary<int, byte>();
        var reduced = new byte[pixels.Length];
        for (int i = 0; i < pixels.Length; i++) {
            byte index;
            if (!nearest.TryGetValue(pixels[i], out index)) {
                int best = int.MaxValue;
                for (int k = 0; k < colors.Count; k++) {
                    int r = (pixels[i] >> 16 & 255) - (colors[k] >> 16 & 255);
                    int g = (pixels[i] >> 8 & 255) - (colors[k] >> 8 & 255);
                    int b = (pixels[i] & 255) - (colors[k] & 255);
                    int far = r * r + g * g + b * b;
                    if (far < best) { best = far; index = (byte)k; }
                }
                nearest[pixels[i]] = index;
            }
            reduced[i] = index;
        }
        var palette = new BitmapPalette(colors.Select(c =>
            Color.FromRgb((byte)(c >> 16), (byte)(c >> 8), (byte)c)).ToList());
        return BitmapSource.Create(width, height, 96, 96, PixelFormats.Indexed8, palette, reduced, width);
    }
}
'@

$edge = @("${env:ProgramFiles(x86)}", $env:ProgramFiles) |
    ForEach-Object { Join-Path $_ 'Microsoft\Edge\Application\msedge.exe' } |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $edge) { throw 'Microsoft Edge is needed to draw the pictures.' }

$temp = Join-Path ([IO.Path]::GetTempPath()) "islet-art-$PID"
New-Item -ItemType Directory $temp | Out-Null
try {
    foreach ($svg in Get-ChildItem $PSScriptRoot -Filter *.svg) {
        $size = ([xml](Get-Content $svg.FullName -Raw -Encoding UTF8)).svg
        $png = Join-Path $temp "$($svg.BaseName).png"
        # A page of its own, since the window cannot be as small as the
        # pictures. What is around the picture is cut off below.
        $page = Join-Path $temp "$($svg.BaseName).html"
        '<!doctype html><meta charset="utf-8"><style>body{margin:0}svg{display:block}</style>' +
            (Get-Content $svg.FullName -Raw -Encoding UTF8) | Set-Content $page -Encoding UTF8
        Start-Process $edge -Wait -ArgumentList @(
            '--headless=new', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=1',
            '--force-color-profile=srgb', '--window-size=900,700', "--user-data-dir=`"$temp\edge`"",
            "--screenshot=`"$png`"", "`"$(([Uri]$page).AbsoluteUri)`""
        )
        $image = New-Object Windows.Media.Imaging.BitmapImage
        $image.BeginInit()
        $image.CacheOption = 'OnLoad'
        $image.UriSource = [Uri]$png
        $image.EndInit()
        $area = New-Object Windows.Int32Rect 0, 0, ([int]$size.width), ([int]$size.height)
        $cut = New-Object Windows.Media.Imaging.CroppedBitmap $image, $area
        # The most common colours exactly as they are, so flat areas stay flat.
        $small = [IsletArt]::Reduce($cut)
        $encoder = New-Object Windows.Media.Imaging.BmpBitmapEncoder
        $encoder.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($small))
        $file = [IO.File]::Create((Join-Path $PSScriptRoot "$($svg.BaseName).bmp"))
        try { $encoder.Save($file) } finally { $file.Close() }
        "$($svg.BaseName).bmp: $($size.width) x $($size.height)"
    }
} finally {
    Remove-Item $temp -Recurse -Force -ErrorAction SilentlyContinue
}
