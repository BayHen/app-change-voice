param([string]$Root = (Join-Path $PSScriptRoot '../src-tauri/resources/vbcable'))
$ErrorActionPreference = 'Stop'
$pin = Get-Content (Join-Path $Root 'package-lock.json') -Raw | ConvertFrom-Json
$archive = Join-Path $Root $pin.archive
if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $pin.sha256) {
    throw 'VB-CABLE archive SHA-256 mismatch. Do not redistribute or run this package.'
}
$actualFiles = @(Get-ChildItem (Join-Path $Root 'package') -File -Recurse)
if ($actualFiles.Count -ne $pin.files.Count) { throw 'VB-CABLE package contains missing or extra files' }
foreach ($file in $pin.files) {
    $path = Join-Path (Join-Path $Root 'package') $file.path
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $file.sha256) {
        throw "VB-CABLE file integrity failure: $($file.path)"
    }
}
foreach ($file in @('VBCABLE_Setup_x64.exe', 'vbaudio_cable64_win10.sys', 'vbaudio_cable64_win10.cat')) {
    $signature = Get-AuthenticodeSignature -LiteralPath (Join-Path (Join-Path $Root 'package') $file)
    if ($signature.Status -ne 'Valid') { throw "Invalid Authenticode signature: $file ($($signature.Status))" }
    if ($signature.SignerCertificate.Thumbprint -ne $pin.signers.$file) {
        throw "Unexpected VB-CABLE signer: $file"
    }
}
Write-Output "Verified original VB-CABLE Pack46, Windows x64 driver $($pin.driverVersion)"
