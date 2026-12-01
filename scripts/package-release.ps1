param([string]$Bundle = 'src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis', [string]$Destination = 'release-artifacts')
$ErrorActionPreference = 'Stop'
$version = (Get-Content package.json -Raw | ConvertFrom-Json).version
$installers = @(Get-ChildItem -LiteralPath $Bundle -Filter "*_${version}_x64-setup.exe" -File)
if ($installers.Count -ne 1) { throw "Expected exactly one installer in $Bundle" }
if (Test-Path -LiteralPath $Destination) { throw 'Use a new output directory to avoid stale release assets' }
New-Item -ItemType Directory -Path $Destination | Out-Null
$name = "VoiceMorph_v${version}_x64_Setup.exe"
Copy-Item -LiteralPath $installers[0].FullName -Destination (Join-Path $Destination $name)
foreach ($file in @('THIRD_PARTY_NOTICES.md', 'RELEASE_NOTES.md', 'PRODUCTION_READINESS.md')) {
    Copy-Item -LiteralPath $file -Destination $Destination
}
$sums = @(Get-ChildItem -LiteralPath $Destination -File | Sort-Object Name | ForEach-Object {
    "$((Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($_.Name)"
})
[IO.File]::WriteAllLines((Join-Path (Resolve-Path $Destination) 'SHA256SUMS.txt'), $sums, [Text.UTF8Encoding]::new($false))
