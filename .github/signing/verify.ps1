# Run on the files returned by SignPath, before embedding or publishing them.
param([Parameter(Mandatory)][string]$Path)

$ErrorActionPreference = 'Stop'
$version = (Get-Content -Raw "$PSScriptRoot/../../crates/islet-app/tauri.conf.json" | ConvertFrom-Json).version

function Assert-IsletSignature([System.IO.FileInfo]$File) {
    $signature = Get-AuthenticodeSignature -LiteralPath $File.FullName
    if ($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode') {
        throw "Invalid Authenticode signature on $($File.Name). $($signature.StatusMessage)"
    }
    $publisher = $signature.SignerCertificate.GetNameInfo('SimpleName', $false)
    if ($publisher -ne 'SignPath Foundation' -or !$signature.TimeStamperCertificate) {
        throw "Expected a timestamped SignPath Foundation signature on $($File.Name). Got '$publisher'."
    }
    if ($File.Extension -eq '.exe' -and
        ($File.VersionInfo.ProductName -ne 'Islet' -or $File.VersionInfo.ProductVersion -ne $version)) {
        throw "Expected Islet $version in $($File.Name)."
    }
    Write-Host "Verified $($File.Name) from $publisher."
}

$installer = Get-Item -LiteralPath $Path
Assert-IsletSignature $installer
if ($installer.Extension -eq '.msi') {
    # An administrative image extracts the payload without installing the app.
    $image = [System.IO.Directory]::CreateTempSubdirectory('islet-verify-')
    try {
        $arguments = '/a "{0}" /qn /norestart TARGETDIR="{1}"' -f $installer.FullName, $image.FullName
        $process = Start-Process msiexec.exe -ArgumentList $arguments -WindowStyle Hidden -PassThru -Wait
        if ($process.ExitCode -ne 0) { throw "MSI extraction failed ($($process.ExitCode))." }
        Assert-IsletSignature (Get-Item -LiteralPath "$($image.FullName)/PFiles/Islet/islet.exe")
    } finally {
        $image.Delete($true)
    }
}
