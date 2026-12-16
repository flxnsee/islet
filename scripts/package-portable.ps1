# Packs the portable Islet: a .zip with islet.exe, the built-in themes and
# an empty data folder, which makes Islet keep everything it saves there.
# Run after Tauri has built the release (`npm run tauri build`), which
# leaves islet.exe in target/release.

$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..')
$version = (Get-Content -Raw "$root/crates/islet-app/tauri.conf.json" | ConvertFrom-Json).version
$release = Join-Path $root 'target/release'
$exe = Get-Item -LiteralPath "$release/islet.exe"
$output = Join-Path $release "bundle/Islet_${version}_x64_portable.zip"

$stage = Join-Path $release 'portable'
$folder = Join-Path $stage 'Islet'
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path "$folder/data" | Out-Null

Copy-Item -LiteralPath $exe.FullName -Destination $folder
# Where the installer puts them, `themes` next to islet.exe (the bundle's
# resources in tauri.conf.json).
Copy-Item -LiteralPath "$root/themes" -Destination "$folder/themes" -Recurse
# An archive leaves out empty folders, so the data folder gets a note.
Set-Content -LiteralPath "$folder/data/README.txt" -Encoding utf8 -Value @'
This folder makes Islet portable.

While it is next to islet.exe, Islet keeps its settings, pinned apps,
themes and everything else it saves in here, and nothing in your user
profile. Move or copy the whole Islet folder and all of it comes along.

Delete this folder and Islet uses your user profile instead, as the
installed Islet does.

Before you delete Islet, quit it and run `islet.exe --clean-up`. That
removes it from the apps that start with Windows and puts the taskbar
back as it was.
'@

New-Item -ItemType Directory -Force -Path (Split-Path $output) | Out-Null
if (Test-Path -LiteralPath $output) { Remove-Item -LiteralPath $output -Force }
Compress-Archive -Path $folder -DestinationPath $output
Remove-Item -LiteralPath $stage -Recurse -Force
Get-Item -LiteralPath $output
