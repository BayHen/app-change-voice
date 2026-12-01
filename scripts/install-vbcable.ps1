param(
    [Parameter(Mandatory = $true)][string]$Root,
    [switch]$Silent,
    [switch]$VerifyOnly
)
$ErrorActionPreference = 'Stop'
$logRoot = Join-Path $env:ProgramData 'VoiceMorph/installer-logs'
New-Item -ItemType Directory -Force $logRoot | Out-Null
$log = Join-Path $logRoot ('vbcable-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.log')
Start-Transcript -Path $log | Out-Null
try {
    & (Join-Path $PSScriptRoot 'verify-vbcable.ps1') -Root $Root
    if ($VerifyOnly) { exit 0 }
    if (![Environment]::Is64BitOperatingSystem -or [Environment]::OSVersion.Version.Build -lt 10240) {
        throw 'VoiceMorph requires Windows 10 or Windows 11 x64.'
    }
    function Get-CableEndpoints {
        $endpoints = @(Get-PnpDevice -Class AudioEndpoint -PresentOnly -ErrorAction Stop | Where-Object Status -eq 'OK')
        $render = @($endpoints | Where-Object FriendlyName -Like 'CABLE Input (VB-Audio Virtual Cable)*')
        $capture = @($endpoints | Where-Object FriendlyName -Like 'CABLE Output (VB-Audio Virtual Cable)*')
        return ($render.Count -gt 0 -and $capture.Count -gt 0)
    }
    $existing = @(Get-CimInstance Win32_PnPSignedDriver -ErrorAction Stop | Where-Object {
        $_.DeviceName -eq 'VB-Audio Virtual Cable' -and $_.IsSigned -eq $true -and $_.DriverProviderName -eq 'VB-Audio Software'
    })
    if ($existing.Count -gt 0) {
        $existing | Select-Object DeviceName, DriverVersion, DriverProviderName | Format-Table
        if (Get-CableEndpoints) { Write-Output 'Compatible endpoint pair already present; shared driver retained.'; exit 0 }
        throw 'Existing shared VB-CABLE driver has incomplete endpoints. Restart Windows and rescan. No driver was replaced or removed.'
    }
    $partial = @(Get-PnpDevice -Class MEDIA -ErrorAction Stop | Where-Object FriendlyName -EQ 'VB-Audio Virtual Cable')
    if ($partial.Count -gt 0) {
        throw 'An existing or partial VB-CABLE device is registered without a verified driver. Restart Windows and use vendor repair guidance. No driver was changed.'
    }
    if ($Silent) {
        throw 'Unattended VB-CABLE setup is blocked: vendor arguments and exit-code contract for Pack46 require confirmation. Run interactive setup.'
    }
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    if (!$principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw 'Administrator privileges required. Rerun the VoiceMorph installer as administrator.'
    }
    $setup = Join-Path $Root 'package/VBCABLE_Setup_x64.exe'
    function Get-AudioDefaults {
        $app = Join-Path $PSScriptRoot '../voicemorph-studio.exe'
        $snapshot = Join-Path $logRoot ([guid]::NewGuid().ToString() + '.json')
        try {
            $probe = Start-Process -FilePath $app -ArgumentList @('--snapshot-audio-defaults', ('"{0}"' -f $snapshot)) -WindowStyle Hidden -Wait -PassThru
            if ($probe.ExitCode -ne 0) { throw "WASAPI snapshot exit code $($probe.ExitCode)" }
            Get-Content -LiteralPath $snapshot -Raw | ConvertFrom-Json
        } catch {
            Write-Warning "Default audio devices could not be recorded: $_"
        } finally {
            if (Test-Path -LiteralPath $snapshot) { Remove-Item -LiteralPath $snapshot }
        }
    }
    $before = Get-AudioDefaults
    Write-Output "Default audio devices before setup: $($before | ConvertTo-Json -Compress)"
    $process = Start-Process -FilePath $setup -WorkingDirectory (Split-Path $setup) -PassThru -Wait
    Write-Output "Vendor setup exit code: $($process.ExitCode)"
    $after = Get-AudioDefaults
    Write-Output "Default audio devices after setup: $($after | ConvertTo-Json -Compress)"
    if ($before -and $after -and (($before.input.id -ne $after.input.id) -or ($before.output.id -ne $after.output.id))) {
        Write-Warning "Windows changed the default audio devices. To restore your choices, open Settings > System > Sound and select the previous input '$($before.input.name)' and output '$($before.output.name)'. See $log."
        Add-Type -AssemblyName System.Windows.Forms
        $answer = [Windows.Forms.MessageBox]::Show(
            "VB-CABLE setup changed your default audio devices.`n`nPrevious input: $($before.input.name)`nPrevious output: $($before.output.name)`n`nOpen Windows Sound Settings to restore these devices?",
            'VoiceMorph', 'YesNo', 'Information')
        if ($answer -eq 'Yes') { Start-Process 'ms-settings:sound' }
    }
    # Do not infer success from undocumented vendor codes. Verify the installed device.
    $installed = @(Get-CimInstance Win32_PnPSignedDriver -ErrorAction Stop | Where-Object {
        $_.DeviceName -eq 'VB-Audio Virtual Cable' -and $_.IsSigned -eq $true -and $_.DriverProviderName -eq 'VB-Audio Software'
    })
    if ($installed.Count -eq 0) { throw "VB-CABLE installation was cancelled or failed (vendor code $($process.ExitCode)). See $log and Windows setupapi.dev.log." }
    Write-Output "Endpoint pair currently available: $(Get-CableEndpoints)"
    @{ installedAt = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() } | ConvertTo-Json |
        Set-Content (Join-Path $logRoot '../vbcable-restart.json') -Encoding ascii
    Write-Output 'Restart Required: vendor requires a Windows restart after driver installation. Rescan in VoiceMorph after reboot.'
    exit 3010
} catch {
    Write-Output "VB-CABLE ERROR: $_. Log: $log"
    exit 1
} finally {
    Stop-Transcript | Out-Null
}
