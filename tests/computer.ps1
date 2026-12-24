# Turns down tracking for real, checks Windows' own settings, then puts everything back.
if (-not $env:CI) { throw 'This changes Windows settings. It is only for the automatic tests.' }
$ErrorActionPreference = 'Stop'
$report = (Resolve-Path out/report.exe).Path
$script:bad = 0
function Check($name, $got, $want) {
    if ("$got" -eq "$want") { "ok    $name" } else { "WRONG $name = $got, wanted $want"; $script:bad++ }
}
function Ask($what) { & $report $what | Out-String | ConvertFrom-Json }
function State($q, $item) { ($q.offers | Where-Object item -eq $item).state }

# Everything the app may touch, for this account and the computer. Missing keys count too.
$keys = @('HKLM\SOFTWARE\Policies', 'HKCU\Software\Policies') + ('AdvertisingInfo', 'Privacy', 'ContentDeliveryManager' | ForEach-Object { "HKCU\Software\Microsoft\Windows\CurrentVersion\$_" }) +
    'HKCU\Software\Microsoft\Speech_OneCore', 'HKCU\Software\Microsoft\Personalization', 'HKCU\Software\Microsoft\InputPersonalization'
function Everything {
    # A missing key writes an error, which is fine.
    $ErrorActionPreference = 'Continue'
    # Windows itself adds SecurityApplied, and reg puts an empty line around each key.
    (($keys | ForEach-Object { "== $_"; & cmd /c "reg query `"$_`" /s 2>nul" }) | Where-Object { $_ -and $_ -notmatch 'AdvertisingInfo\\SecurityApplied' }) -join "`n"
}
# What Windows' own Settings page shows. Only Windows 11 has these pages in this form.
function Switches($page) {
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
    Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep 1
    Start-Process "ms-settings:$page"
    Start-Sleep 6
    $ui = [Windows.Automation.AutomationElement]
    $can = New-Object Windows.Automation.PropertyCondition($ui::IsTogglePatternAvailableProperty, $true)
    foreach ($w in $ui::RootElement.FindAll('Children', [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -eq 'Settings' }) {
        foreach ($t in $w.FindAll('Descendants', $can)) { "$($t.Current.Name) = $($t.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Current.ToggleState)" }
    }
}
$client = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').InstallationType -eq 'Client'
$ads = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo'
New-Item -Force $ads | New-ItemProperty -Name Enabled -Value 1 -PropertyType DWord -Force | Out-Null

# These machines come with a rule of their own for this. The app leaves such rules alone, so check that, then take it away.
$reports = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection'
if ((Get-ItemProperty $reports -ErrorAction SilentlyContinue).AllowTelemetry -ne $null) {
    Check 'an existing rule is left alone' (State (Ask 'quiet') 'diagnostics') 'managed'
    Remove-ItemProperty $reports AllowTelemetry
}

$before = Everything
$q = Ask 'quiet'
$q.offers | ForEach-Object { "      $($_.item): $($_.state) $($_.note)" }
if ($client) { 'Settings before:'; Switches 'privacy-general' | ForEach-Object { "      $_" } }
$can = @($q.offers | Where-Object state -eq 'ready' | ForEach-Object item)
Check 'most of it can be turned down' ($can.Count -ge 8) $true
Check 'turning it down' (& $report down ($can -join ',')) 'done'
$q = Ask 'quiet'
Check 'all of it is on record' (@($can | Where-Object { (State $q $_) -ne 'ours' }) -join ',') ''
Check 'advertising number is off' (Get-ItemProperty $ads).Enabled 0
Check 'Windows reports only what is required' (Get-ItemProperty $reports).AllowTelemetry 1
if ($client) {
    'Settings after:'
    foreach ($p in 'privacy-general', 'privacy-speechtyping', 'privacy-speech', 'privacy-feedback', 'clipboard') {
        "  $p"
        $seen = @(Switches $p)
        $seen | ForEach-Object { "      $_" }
        if ($p -eq 'privacy-general') { Check 'Settings agrees about the advertising number' ([bool]($seen -match 'advertising ID.*= Off')) $true }
    }
    Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
}
Check 'putting one back' (& $report back ads) 'done'
Check 'that one is back' (Get-ItemProperty $ads).Enabled 1
Get-Process firefox -ErrorAction SilentlyContinue | Stop-Process -Force
Check 'putting everything back' (& $report everything-back) 'done'
$after = Everything
if ($after -ne $before) { Compare-Object ($before -split "`n") ($after -split "`n") | Out-String }
Check 'everything is exactly as before' ($after -eq $before) $true
Check 'the undo record is gone' (Test-Path 'HKLM:\SOFTWARE\CyberClutterCleaner') $false

'', 'A standard account, with an administrator giving permission'
$plain = 'Tuneup-' + [guid]::NewGuid().ToString('N')
$name = 'quiettester'
New-LocalUser $name -Password (ConvertTo-SecureString $plain -AsPlainText -Force) | Out-Null
Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $name
New-Item -ItemType Directory -Force C:\quiet | Out-Null
icacls C:\quiet /grant "${name}:(OI)(CI)M" | Out-Null
Copy-Item $report C:\quiet\
$cred = New-Object PSCredential("$env:COMPUTERNAME\$name", (ConvertTo-SecureString $plain -AsPlainText -Force))
# Stays signed in while the administrator's part runs.
$session = Start-Process cmd.exe '/c ping -n 60 127.0.0.1 >nul' -Credential $cred -LoadUserProfile -WorkingDirectory C:\quiet -PassThru
Start-Sleep 5
$sid = (Get-LocalUser $name).SID.Value
Start-Process $report "--admin turn-down search,ads $sid" -Wait
Start-Process cmd.exe '/c C:\quiet\report.exe quiet > C:\quiet\quiet.json 2>&1' -Credential $cred -LoadUserProfile -WorkingDirectory C:\quiet -Wait
$theirs = Get-Content C:\quiet\quiet.json -Raw | ConvertFrom-Json
Check 'their settings changed' "$(State $theirs 'search') $(State $theirs 'ads')" 'ours ours'
Check 'the administrator''s did not' (Get-ItemProperty $ads).Enabled 1
Start-Process $report "--admin put-everything-back $sid" -Wait
Check 'and theirs are put back' (Test-Path 'HKLM:\SOFTWARE\CyberClutterCleaner') $false
$session | Stop-Process -Force -ErrorAction SilentlyContinue

'', 'Alerts and the firewall'
$profile1 = "$env:LOCALAPPDATA\Microsoft\Edge\User Data\Profile 77"
New-Item -ItemType Directory -Force $profile1 | Out-Null
'{"profile":{"content_settings":{"exceptions":{"notifications":{"https://win-prize.example:443,*":{"setting":1},"https://no.example:443,*":{"setting":2}}}}}}' | Set-Content "$profile1\Preferences" -Encoding ascii
$alerts = (Ask 'computer') | Where-Object id -eq 'alerts'
Check 'finds the site that can send alerts' ($alerts.items -join ',') 'win-prize.example (in Edge)'
Remove-Item -Recurse $profile1
Set-NetFirewallProfile -All -Enabled False
Check 'turning on the firewall' (& $report firewall) 'done'
Check 'it is on for every network' @(Get-NetFirewallProfile | Where-Object Enabled -ne 'True').Count 0
''
if ($script:bad) { throw "$($script:bad) answers were wrong" }
'Tracking, alerts, firewall and undo work.'
