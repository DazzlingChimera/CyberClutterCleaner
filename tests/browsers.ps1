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
$root = "$env:LOCALAPPDATA\Google\Chrome\User Data"
$exe = 'C:\Program Files\Google\Chrome\Application\chrome.exe'

function RemoveChrome($what) {
    '', $what
    if (-not (Has 'Google Chrome')) { "WRONG Chrome isn't in the list"; $script:bad++; return }
    "      $((Browsers | Where-Object id -eq 'Google Chrome').how)"
    # Open, the way it would be for a person, with something saved.
    Start-Process $exe '--no-first-run about:blank'
    for ($i = 0; $i -lt 30 -and -not (Test-Path "$root\Local State"); $i++) { Start-Sleep 1 }
    'kept' | Set-Content "$root\saved.txt"
    Check 'refuses to delete what Chrome saved while Chrome is here' (& $report forget 'Google Chrome') 'Remove the browser first.'
    $time = Measure-Command { $script:said = & $report remove 'Google Chrome' }
    Check 'Chrome is removed' $said 'true'
    "      took $([math]::Round($time.TotalSeconds)) seconds"
    Check 'its program is gone' (Test-Path $exe) $false
    Check 'it is off the list' (Has 'Google Chrome') $false
    Check 'what it saved is still here' "$(Test-Path "$root\saved.txt") $(& $report left 'Google Chrome')" 'True true'
}

'What is here:'
Browsers | ForEach-Object { "      $($_.id): $($_.name), $($_.how)" }
Check 'WebView2 is never in the list' ([bool]((Browsers).id -match 'WebView')) $false
Check 'Edge is left to Windows' (Browsers | Where-Object id -eq 'Microsoft Edge').how 'edge'
Check 'and refused' ((& $report remove 'Microsoft Edge') -like '*only be removed in Windows*') $true
Check 'something that is not a browser is not touched' (& $report forget '..\..\Documents') "We don't know where this browser kept its things."
Check 'Firefox is still here' ([bool]((& $report setup | Out-String | ConvertFrom-Json).firefox -eq 'ready')) $true

if (Has 'Google Chrome') { RemoveChrome 'Chrome as it came with this computer' }
'', "Chrome from Google's ordinary installer"
$setup = "$env:TEMP\ChromeStandaloneSetup64.exe"
# Not Invoke-WebRequest, which is very slow with big files in Windows' own PowerShell.
curl.exe --silent --show-error --fail --location --max-time 180 --output $setup https://dl.google.com/chrome/install/ChromeStandaloneSetup64.exe
if ($LASTEXITCODE) { throw "Chrome's installer didn't download" }
"      downloaded $([math]::Round((Get-Item $setup).Length / 1MB)) MB"
# Not -Wait, because that also waits for Google's updater, which stays around.
$running = Start-Process $setup '/silent /install' -PassThru
if (-not $running.WaitForExit(300000)) { throw "Google's installer is still going after 5 minutes" }
for ($i = 0; $i -lt 120 -and -not ((Has 'Google Chrome') -and (Test-Path $exe)); $i++) { Start-Sleep 1 }
"      Google's installer ended with $($running.ExitCode)"
RemoveChrome "Removing that one"

Check 'deleting what it saved' (& $report forget 'Google Chrome') 'done'
Check 'that is gone' "$(Test-Path $root) $(Test-Path "$root (deleting)") $(& $report left 'Google Chrome')" 'False False false'
Check 'the window can still be drawn' ([bool](Get-ChildItem 'C:\Program Files (x86)\Microsoft\EdgeWebView\Application' -Recurse -Filter msedgewebview2.exe -ErrorAction SilentlyContinue)) $true
''
if ($script:bad) { throw "$($script:bad) answers were wrong" }
'Removing browsers works.'
