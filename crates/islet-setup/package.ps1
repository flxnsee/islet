# Run after Tauri has built the x64 MSI. The updater still consumes that MSI.
param([switch]$Verify)

$ErrorActionPreference = 'Stop'
$version = (Get-Content -Raw "$PSScriptRoot/../islet-app/tauri.conf.json" | ConvertFrom-Json).version
$release = Join-Path $PSScriptRoot '../../target/release'
$package = Get-Item "$release/bundle/msi/Islet_${version}_x64_en-US.msi"
$output = "$release/bundle/Islet_${version}_x64_Setup.exe"

# Use the component registered by this exact package to locate the installed app.
$installer = New-Object -ComObject WindowsInstaller.Installer
$database = $installer.OpenDatabase($package.FullName, 0)
$view = $database.OpenView('SELECT `ComponentId` FROM `Component` WHERE `KeyPath` = ''Path''')
$view.Execute()
$component = $view.Fetch().StringData(1)
$view.Close()
if (!$component) { throw 'No application component in the MSI.' }

try {
    $env:ISLET_SETUP_MSI = $package.FullName
    $env:ISLET_COMPONENT = $component
    if ($Verify) {
        cargo test --locked --package islet-setup
        if ($LASTEXITCODE -ne 0) { throw 'Islet Setup verification failed.' }
    }
    cargo build --locked --release --package islet-setup
    if ($LASTEXITCODE -ne 0) { throw 'Islet Setup build failed.' }
    Copy-Item -LiteralPath "$release/islet-setup.exe" -Destination $output
    Get-Item -LiteralPath $output
} finally {
    Remove-Item Env:ISLET_SETUP_MSI, Env:ISLET_COMPONENT -ErrorAction SilentlyContinue
}
