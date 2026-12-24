# Opens each settings page with the real program and checks that the right window appears.
if (-not $env:CI) { throw 'This opens many windows. It is only for the automatic tests.' }
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$ui = [Windows.Automation.AutomationElement]
$any = [Windows.Automation.Condition]::TrueCondition
$bad = 0

function Words {
    foreach ($w in $ui::RootElement.FindAll('Children', $any)) {
        $name = $w.Current.Name
        "[$name] $((Get-Process -Id $w.Current.ProcessId -ErrorAction SilentlyContinue).Name)"
        if ($name -eq 'Settings') {
            foreach ($t in $w.FindAll('Descendants', $any)) { if ($t.Current.Name) { $t.Current.Name } }
        }
    }
}
# In this order, each Settings page has to replace the one before it.
$pages = [ordered]@{
    updates = 'Check for updates'; privacy = 'Find my device|App permissions'; programs = 'Sort by|Search apps'
    browsers = 'Set defaults for applications|Set a default'; bitlocker = '\[BitLocker Drive Encryption\]'
    prompts = '\[User Account Control Settings\]'; security = '\[Windows Security\]'
    edge = '\] msedge$'; firefoxpasswords = '\[Passwords.*Firefox'
    location = 'Location services|Location for this device'; taskbar = 'Taskbar behaviors'
    bitwardensignup = '\[.*Bitwarden.*Firefox'; bitwardentwostep = '\[Bitwarden Web'; bitwardenimport = '\[Bitwarden Web'
}
# These browsers have never been opened here, and would show a welcome window first.
New-Item -Force 'HKLM:\SOFTWARE\Policies\Microsoft\Edge' | New-ItemProperty -Name HideFirstRunExperience -Value 1 -PropertyType DWord -Force | Out-Null
$chrome = "$env:LOCALAPPDATA\Google\Chrome\User Data"
New-Item -ItemType Directory -Force $chrome | Out-Null
New-Item -ItemType File -Force "$chrome\First Run" | Out-Null
# The server edition has no Clipboard page.
if ((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').InstallationType -eq 'Client') { $pages.clipboard = 'Clipboard history' }
# Not every test computer has Chrome.
if (Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\chrome.exe') { $pages.chrome = '\] chrome$' }
foreach ($page in $pages.Keys) {
    & out/report.exe open $page
    $found = $false
    for ($i = 0; $i -lt 15 -and -not $found; $i++) {
        Start-Sleep 1
        try { $words = @(Words) } catch { continue }
        $found = [bool]($words -match $pages[$page])
    }
    if ($found) { "ok    ${page}: $($words -match $pages[$page] | Select-Object -First 1)" } else { "WRONG $page never showed $($pages[$page])"; $bad++; $words | Select-Object -First 60 | ForEach-Object { "      $_" } }
}
if ($bad) { throw "$bad pages were wrong" }
