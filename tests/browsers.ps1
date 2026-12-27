# Removes real browsers with the built program, and checks what stays behind. Runs last, because the other tests use them.
if (-not $env:CI) { throw 'This removes browsers. It is only for the automatic tests.' }
$ErrorActionPreference = 'Stop'
$report = (Resolve-Path out/report.exe).Path
$script:bad = 0
function Check($name, $got, $want) {
    if ("$got" -eq "$want") { "ok    $name" } else { "WRONG $name = $got, wanted $want"; $script:bad++ }
}
function Browsers { $list = & $report browsers | Out-String | ConvertFrom-Json; @($list | ForEach-Object { $_ }) }
function Has($id) { [bool](Browsers | Where-Object id -eq $id) }
$chrome = "$env:LOCALAPPDATA\Google\Chrome\User Data"
$brave = "$env:LOCALAPPDATA\BraveSoftware\Brave-Browser\User Data"

function Remove($id, $root, $places) {
    '', "Removing $id"
    $exe = $places | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $exe -or -not (Has $id)) { "WRONG $id isn't here, or isn't in the list"; $script:bad++; return }
    "      $((Browsers | Where-Object id -eq $id).how), $exe"
    # Open, the way it would be for a person, with something saved.
    Start-Process $exe '--no-first-run about:blank'
    for ($i = 0; $i -lt 30 -and -not (Test-Path "$root\Local State"); $i++) { Start-Sleep 1 }
    'kept' | Set-Content "$root\saved.txt"
    Check 'refuses to delete what it saved while it is here' (& $report forget $id) 'Remove the browser first.'
    $time = Measure-Command { $script:said = & $report remove $id }
    Check 'it is removed' $said 'true'
    "      took $([math]::Round($time.TotalSeconds)) seconds"
    Check 'its program is gone' (Test-Path $exe) $false
    Check 'it is off the list' (Has $id) $false
    Check 'what it saved is still here' "$(Test-Path "$root\saved.txt") $(& $report left $id)" 'True true'
    Check 'deleting what it saved' (& $report forget $id) 'done'
    Check 'that is gone' "$(Test-Path $root) $(Test-Path "$root (deleting)") $(& $report left $id)" 'False False false'
}

'What is here:'
Browsers | ForEach-Object { "      $($_.id): $($_.name), $($_.how)" }
Check 'WebView2 is never in the list' ([bool]((Browsers).id -match 'WebView')) $false
Check 'Edge is left to Windows' (Browsers | Where-Object id -eq 'Microsoft Edge').how 'edge'
Check 'and refused' ((& $report remove 'Microsoft Edge') -like '*only be removed in Windows*') $true
Check 'something that is not a browser is not touched' (& $report forget '..\..\Documents') "We don't know where this browser kept its things."
Check 'Firefox is still here' ([bool]((& $report setup | Out-String | ConvertFrom-Json).firefox -eq 'ready')) $true

# Chrome is here already, put in by Windows' own installer (MSI). Google's updates are switched off on these computers, so
# its ordinary installer does nothing. Brave's works, and leaves the uninstaller that Chrome and most others have at home.
Remove 'Google Chrome' $chrome @('C:\Program Files\Google\Chrome\Application\chrome.exe')

$setup = "$env:TEMP\BraveSetup.exe"
$arm = if ((Get-CimInstance Win32_Processor | Select-Object -First 1).Architecture -eq 12) { 'Arm64' } else { '' }
# Not Invoke-WebRequest, which is very slow with big files in Windows' own PowerShell.
curl.exe --silent --show-error --fail --location --max-time 180 --output $setup "https://github.com/brave/brave-browser/releases/latest/download/BraveBrowserStandaloneSilentSetup$arm.exe"
if ($LASTEXITCODE) { throw "Brave's installer didn't download" }
$running = Start-Process $setup -PassThru
for ($i = 0; $i -lt 180 -and -not (Has 'Brave'); $i++) { Start-Sleep 1 }
'', "Brave's installer: $(if ($running.HasExited) { "ended with $($running.ExitCode)" } else { 'still going' }), after $i seconds"
Get-ChildItem 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall', 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' -ErrorAction SilentlyContinue |
    Get-ItemProperty | Where-Object { "$($_.DisplayName)" -like '*Brave*' } | ForEach-Object { "      $($_.DisplayName): $($_.UninstallString)" }
Remove 'Brave' $brave @("$env:ProgramFiles\BraveSoftware\Brave-Browser\Application\brave.exe", "$env:LOCALAPPDATA\BraveSoftware\Brave-Browser\Application\brave.exe")

Check 'the window can still be drawn' ([bool](Get-ChildItem 'C:\Program Files (x86)\Microsoft\EdgeWebView\Application' -Recurse -Filter msedgewebview2.exe -ErrorAction SilentlyContinue)) $true
''
if ($script:bad) { throw "$($script:bad) answers were wrong" }
'Removing browsers works.'
