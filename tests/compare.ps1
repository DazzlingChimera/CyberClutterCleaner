# Runs the quick check on this computer and compares it with Windows' own admin tools.
# It changes settings to test them, so only run it on a throwaway computer.
if (-not $env:CI) { throw 'This changes Windows settings. It is only for the automatic tests.' }
$ErrorActionPreference = 'Stop'
$report = (Resolve-Path out/report.exe).Path
New-Item -ItemType Directory -Force results | Out-Null
$script:bad = 0

function Check($name, $got, $want) {
    if ("$got" -eq "$want") { "ok    $name = $got" } else { "WRONG $name = $got, Windows says $want"; $script:bad++ }
}
function Look($name) {
    $text = & $report | Out-String
    $text | Set-Content "results/$name.json"
    $text | ConvertFrom-Json
}
function Status($r, $id) { ($r.findings | Where-Object id -eq $id).status }

$time = Measure-Command { $r = Look 'admin' }
"Took $([math]::Round($time.TotalSeconds, 1)) seconds"
$r.findings | ForEach-Object { "      $($_.status): $($_.title) $($_.items -join ', ') $($_.detail)" }
''
$cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
$client = $cv.InstallationType -eq 'Client'
Check 'build' $r.facts.os.Ok.build ([Environment]::OSVersion.Version.Build)
Check 'edition' $r.facts.os.Ok.edition (Get-WindowsEdition -Online).Edition
Check 'restart needed' $r.facts.updates.Ok.restart_needed (New-Object -ComObject Microsoft.Update.SystemInfo).RebootRequired
Check 'firewall' $r.facts.firewall.Ok $(if ((Get-NetFirewallProfile | Where-Object Enabled -ne 'True')) { 'Bad' } else { 'Good' })
if ($client) {
    $av = Get-MpComputerStatus
    "      Defender on: $($av.AntivirusEnabled), real-time: $($av.RealTimeProtectionEnabled), passive: $($av.AMRunningMode)"
} else {
    # Server editions have no Windows Security service, so the honest answer is "couldn't check".
    Check 'antivirus on server' (Status $r 'antivirus') 'unknown'
}
try {
    $v = Get-BitLockerVolume -MountPoint $env:SystemDrive
    "      BitLocker: $($v.VolumeStatus), protection $($v.ProtectionStatus)"
    $want = if ($v.ProtectionStatus -eq 'On') { 'On' } elseif ($v.VolumeStatus -eq 'FullyDecrypted') { 'Off' } else { 'other' }
    if ($want -ne 'other') { Check 'encryption' $r.facts.encryption.Ok $want }
} catch { "      BitLocker tool not here: $_" }
"      shell says: $($r.facts.encryption | ConvertTo-Json -Compress)"
"      newest hotfix: $((Get-HotFix | Sort-Object InstalledOn | Select-Object -Last 1).InstalledOn)"
Check 'Firefox installed' $r.facts.firefox_installed.Ok (Test-Path "$env:ProgramFiles\Mozilla Firefox\firefox.exe")

'', 'Turning things off to see it notice'
$key = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System'
$old = Get-ItemProperty $key
Set-ItemProperty $key ConsentPromptBehaviorAdmin 5; Set-ItemProperty $key EnableLUA 1
Check 'asks first, on' (Status (Look 'asks-on') 'asks-first') 'good'
Set-ItemProperty $key ConsentPromptBehaviorAdmin 0
Check 'asks first, off' (Status (Look 'asks-off') 'asks-first') 'attention'
Set-ItemProperty $key ConsentPromptBehaviorAdmin $old.ConsentPromptBehaviorAdmin
Set-ItemProperty $key EnableLUA $old.EnableLUA
foreach ($on in 'True', 'False') {
    Set-NetFirewallProfile -All -Enabled $on
    Check "firewall, turned on: $on" (Status (Look "firewall-$on") 'firewall') $(if ($on -eq 'True') { 'good' } else { 'attention' })
}
Set-NetFirewallProfile -Name Public -Enabled True
Check 'firewall, only partly on' (Status (Look 'firewall-part') 'firewall') 'attention'
Set-NetFirewallProfile -All -Enabled True
$ext = "$env:LOCALAPPDATA\Google\Chrome\User Data\Default\Extensions\nngceckbapebfimnlniiiahkandclblb\1.0_0"
New-Item -ItemType Directory -Force $ext | Out-Null
'{"name":"Bitwarden","host_permissions":["<all_urls>"]}' | Set-Content "$ext\manifest.json" -Encoding ascii
Check 'finds Bitwarden in Chrome' (Status (Look 'bitwarden') 'password-manager') 'good'
$root = "$env:LOCALAPPDATA\Google\Chrome\User Data"
icacls $root /deny "$($env:USERNAME):(RD)" | Out-Null
Check 'blocked folder' (Status (Look 'blocked') 'extensions') 'unknown'
icacls $root /remove:d $env:USERNAME | Out-Null
Remove-Item -Recurse $ext

'', 'An encrypted drive'
if (Get-Command Enable-BitLocker -ErrorAction SilentlyContinue) {
    $disk = 'C:\test.vhdx'
    "create vdisk file=$disk maximum=300 type=expandable`nselect vdisk file=$disk`nattach vdisk`ncreate partition primary`nformat fs=ntfs quick`nassign letter=V" | diskpart | Out-Null
    $env:SystemDrive = 'V:'
    Check 'plain drive' (Status (Look 'drive-plain') 'encryption') 'attention'
    $secret = ConvertTo-SecureString ([guid]::NewGuid().ToString()) -AsPlainText -Force
    try {
        Enable-BitLocker V: -PasswordProtector $secret -UsedSpaceOnly -WarningAction SilentlyContinue | Out-Null
        for ($i = 0; $i -lt 30 -and (Get-BitLockerVolume V:).VolumeStatus -ne 'FullyEncrypted'; $i++) { Start-Sleep 1 }
        Check 'encrypted drive' (Status (Look 'drive-encrypted') 'encryption') 'good'
        Suspend-BitLocker V: -RebootCount 0 | Out-Null
        Check 'paused encryption' (Status (Look 'drive-paused') 'encryption') 'attention'
    } catch { "      Could not encrypt the test drive: $_" }
    $env:SystemDrive = 'C:'
}

'', 'As a standard user'
$plain = 'Tuneup-' + [guid]::NewGuid().ToString('N')
$pass = ConvertTo-SecureString $plain -AsPlainText -Force
New-LocalUser tester -Password $pass | Out-Null
Add-LocalGroupMember -SID 'S-1-5-32-545' -Member tester
New-Item -ItemType Directory -Force C:\shared | Out-Null
icacls C:\shared /grant 'tester:(OI)(CI)M' | Out-Null
Copy-Item $report C:\shared\
function AsTester($command) {
    $p = Start-Process cmd.exe $command -Credential $cred -LoadUserProfile -WorkingDirectory C:\shared -PassThru
    if (-not $p.WaitForExit(60000)) { "WRONG took over a minute: $command"; $script:bad++ }
}
$cred = New-Object PSCredential("$env:COMPUTERNAME\tester", $pass)
@'
$ErrorActionPreference = 'Continue'
whoami /groups | Select-String 'S-1-5-32-544|Mandatory'
"padlock via Shell: $((New-Object -ComObject Shell.Application).NameSpace('C:').Self.ExtendedProperty('System.Volume.BitLockerProtection'))"
"padlock via This PC: $((New-Object -ComObject Shell.Application).NameSpace(17).Items() | ForEach-Object { $_.Path + '=' + $_.ExtendedProperty('System.Volume.BitLockerProtection') })"
"filesystem via Shell: $((New-Object -ComObject Shell.Application).NameSpace('C:').Self.ExtendedProperty('System.Volume.FileSystem'))"
reg query HKLM\SYSTEM\CurrentControlSet\Control\BitLockerStatus
manage-bde -status C:
'@ | Set-Content C:\shared\probe.ps1
Copy-Item C:\shared\probe.ps1 C:\shared\probe-admin.ps1
'--- probe as admin'; powershell -NoProfile -ExecutionPolicy Bypass -File C:\shared\probe-admin.ps1 2>&1 | Out-String
AsTester '/c powershell -NoProfile -ExecutionPolicy Bypass -File C:\shared\probe.ps1 > C:\shared\probe.txt 2>&1'
'--- probe as standard'; Get-Content C:\shared\probe.txt
AsTester '/c C:\shared\report.exe > C:\shared\standard.json 2>&1'
$s = Get-Content C:\shared\standard.json -Raw
$s | Set-Content results/standard.json
$s = $s | ConvertFrom-Json
$s.findings | ForEach-Object { "      $($_.status): $($_.title) $($_.detail)" }
foreach ($f in 'os', 'updates', 'antivirus', 'encryption', 'programs') {
    Check "standard user reads $f" ([bool]($s.facts.$f.PSObject.Properties.Name -contains 'Ok')) ([bool]($r.facts.$f.PSObject.Properties.Name -contains 'Ok'))
}
''
if ($script:bad) { throw "$($script:bad) answers were wrong" }
'Everything matched.'
