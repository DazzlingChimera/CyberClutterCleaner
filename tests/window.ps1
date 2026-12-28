# Presses the real buttons in the real window, the way a screen reader would, and saves pictures.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
New-Item -ItemType Directory -Force results | Out-Null
Add-Type -Namespace Win -Name Message -MemberDefinition '
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr window, int message, IntPtr a, string text);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string kind, string title);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr window, int id);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, int message, IntPtr a, IntPtr b);'
$ui = [Windows.Automation.AutomationElement]
$all = [Windows.Automation.TreeScope]::Descendants
# A copy with an awkward name, because this one deletes itself at the end.
$copy = "$env:USERPROFILE\Downloads\Cyber & Clutter! 100%TEMP% (1).exe"
New-Item -ItemType Directory -Force (Split-Path $copy) | Out-Null
Copy-Item out/CyberClutterCleaner.exe $copy
$app = Start-Process -FilePath $copy -PassThru

function Find($type, $name, $seconds = 40) {
    $type = [Windows.Automation.ControlType]::$type
    $what = New-Object Windows.Automation.AndCondition @(
        (New-Object Windows.Automation.PropertyCondition($ui::ControlTypeProperty, $type)),
        (New-Object Windows.Automation.PropertyCondition($ui::NameProperty, $name)))
    $until = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $until) {
        $app.Refresh()
        if ($app.HasExited) { throw "The program closed by itself, code $($app.ExitCode)" }
        if ($app.MainWindowHandle -ne 0) {
            $found = $ui::FromHandle($app.MainWindowHandle).FindFirst($all, $what)
            if ($found) { return $found }
        }
        Start-Sleep -Milliseconds 300
    }
    throw "Never saw the $name"
}
function ChooseFile($title, $file) {
    # Windows' file window only half answers the way screen readers ask, so this goes by its parts.
    for ($i = 0; $i -lt 60; $i++) {
        Start-Sleep -Milliseconds 500
        $window = [Win.Message]::FindWindowEx([IntPtr]::Zero, [IntPtr]::Zero, '#32770', $title)
        $box = $window
        foreach ($part in 'ComboBoxEx32', 'ComboBox', 'Edit') {
            if ($box -ne [IntPtr]::Zero) { $box = [Win.Message]::FindWindowEx($box, [IntPtr]::Zero, $part, [NullString]::Value) }
        }
        if ($box -ne [IntPtr]::Zero) {
            Start-Sleep 2
            [Win.Message]::SendMessage($box, 0x000C, [IntPtr]::Zero, $file) | Out-Null # WM_SETTEXT
            Picture '9-choose'
            [Win.Message]::PostMessage([Win.Message]::GetDlgItem($window, 1), 0x00F5, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null # BM_CLICK on Open
            return
        }
    }
    throw "Never saw the window called $title"
}
# The one screen on show, by the names its parts have in the page.
function Part($id) {
    $what = New-Object Windows.Automation.PropertyCondition($ui::AutomationIdProperty, $id)
    for ($i = 0; $i -lt 40; $i++) {
        $app.Refresh()
        if ($app.HasExited) { throw "The program closed by itself, code $($app.ExitCode)" }
        $found = $ui::FromHandle($app.MainWindowHandle).FindFirst($all, $what)
        if ($found) { return $found }
        Start-Sleep -Milliseconds 250
    }
    throw "Never saw the part called $id"
}
# Presses the yellow button, screen after screen, until this title shows.
function GoTo($title) {
    for ($i = 0; $i -lt 40; $i++) {
        $now = (Part 'headline').Current.Name
        if ($now -like $title) { "at    $now" | Out-Host; return }
        Press (Part 'next')
        # A question that takes several screens keeps its title.
        for ($k = 0; $k -lt 16; $k++) {
            Start-Sleep -Milliseconds 250
            if ((Part 'headline').Current.Name -ne $now) { break }
        }
    }
    throw "Never reached $title"
}
function Press($button) {
    $name = $button.Current.Name
    "press $name" | Out-Host
    # The screen can take a moment to catch up.
    for ($i = 0; $i -lt 20 -and -not $button.Current.IsEnabled; $i++) { Start-Sleep -Milliseconds 250 }
    if (-not $button.Current.IsEnabled) { throw "$name stayed greyed out" }
    $pattern = $null
    # Buttons that show and hide something are expanded instead of pressed.
    if ($button.TryGetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$pattern)) { $pattern.Expand() }
    else { $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
}
function Picture($name) {
    Start-Sleep 1
    $b = [Windows.Forms.SystemInformation]::VirtualScreen
    $img = New-Object Drawing.Bitmap $b.Width, $b.Height
    [Drawing.Graphics]::FromImage($img).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
    $img.Save("$pwd/results/$name.png")
}

try {
    $start = Find 'Button' 'Start'
    Picture '1-start'
    $time = Measure-Command { Press $start; $script:go = Find 'Button' "Let's go" }
    "Results showed after $([math]::Round($time.TotalSeconds, 1)) seconds"
    Press (Find 'Button' 'See everything we checked')
    Start-Sleep 1
    Picture '2-results'
    Press (Find 'Button' 'Copy results')
    Start-Sleep 1
    $copied = Get-Clipboard -Raw
    $copied
    $lines = @($copied -split "`r?`n" | Where-Object { $_ })
    if ($lines.Count -ne 10) { throw "Expected 10 results, got $($lines.Count)" }

    # Firefox and Bitwarden, starting with why.
    $rules = 'HKLM\SOFTWARE\Policies'
    function Rules { (& reg query $rules /s) -join "`n" }
    $before = Rules
    Press $go
    GoTo 'Why not save them*'
    Picture '3-why'
    Press (Part 'next')
    $set = try { Find 'Button' 'Set up Firefox' 5 } catch { Find 'Button' 'Install Firefox' 5 }
    Picture '4-firefox'
    Press $set
    Find 'Button' 'Open Firefox' 600 | Out-Null
    Picture '5-firefox-done'
    foreach ($r in 'dns.quad9.net', 'OfferToSaveLogins\s+REG_DWORD\s+0x0', '446900e4-71c2-419f-a6a7-df9c091e268b') { if ((Rules) -notmatch $r) { throw "The window did not set $r" } }
    GoTo 'Do you have a Bitwarden account?'
    GoTo 'Turn it on'
    Picture '6-bitwarden'
    GoTo 'That step is done'

    # The password move. The passwords are made up, and tests/passwords.py checks that none is left anywhere.
    $file = "$env:USERPROFILE\Downloads\Window test passwords.csv"
    Copy-Item tests/made-up-passwords.csv $file
    Press (Find 'Button' 'Carry on')
    Press (Find 'Button' 'Chrome')
    GoTo 'Let this app check the file'
    Picture '8-move'
    Press (Find 'Button' 'Choose the file')
    ChooseFile 'Choose the password file' $file
    Find 'Text' '7 logins found' 90 | Out-Null
    Picture '10-found'
    Press (Find 'Button' 'Close')
    Start-Sleep 2
    $app.Refresh()
    if ($app.HasExited) { throw 'It closed without mentioning the password file' }
    if (-not (Test-Path $file)) { throw 'The file went too early' }
    GoTo 'Did they arrive?'
    Press (Find 'Button' 'Yes, delete the password file')
    $unused = Find 'CheckBox' 'tuneup-forum.net' 30
    if (Test-Path $file) { throw 'The password file is still there' }
    Picture '11-deleted'
    # One account nobody uses. It goes to the next step, and not on the to-do list.
    $unused.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle()
    Picture '11-unused'
    Press (Part 'next')
    Find 'Text' 'The file is deleted' | Out-Null
    Press (Find 'Button' 'Save my to-do list')
    Find 'Button' 'Open the list' 120 | Out-Null
    $list = "$([Environment]::GetFolderPath('Desktop'))\Password to-do list.html"
    if (-not (Test-Path $list)) { throw 'No list on the desktop' }
    if ((Get-Content $list -Raw) -match 'tuneup-forum') { throw 'The account to close is on the to-do list' }
    Press (Find 'Button' 'Open the list')
    Start-Sleep 8
    Picture '13-list'
    Press (Find 'Button' "No, that's all")
    Press (Find 'Button' 'Carry on')

    # Closing it. The made-up site doesn't exist, so its page isn't opened. Nobody's address is looked up here.
    Find 'Text' '1 account to close' | Out-Null
    Press (Part 'next')
    Find 'Text' 'Close your tuneup-forum.net account' | Out-Null
    Picture '12-close'
    Press (Find 'Button' "It's closed")
    GoTo "Look for accounts you've forgotten"
    Press (Find 'Button' 'Skip this')
    Press (Find 'Button' 'Gmail')
    # Set directly, not typed: keys go to whichever window is in front, and that can be the browser with the to-do list.
    (Find 'Edit' 'Company name').GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue('tumb')
    Press (Find 'Button' 'Tumblr')
    Find 'Button' 'Remove Tumblr' | Out-Null
    Picture '12-typed'
    GoTo 'Close your Tumblr account'
    Press (Find 'Button' 'Not now')
    Press (Find 'Button' 'Put the list on my desktop')
    Find 'Text' 'The list is on your desktop' | Out-Null
    if ((Get-Content "$([Environment]::GetFolderPath('Desktop'))\Accounts to close.html" -Raw) -notmatch 'https://www.tumblr.com/account/delete') { throw 'The list to close has no link' }
    GoTo 'That step is done'
    Press (Part 'next')

    # Old browsers. tests/browsers.ps1 removes them for real, after the tests that still need them.
    Find 'Button' 'Skip this step' | Out-Null
    Picture '14-old'
    Press (Part 'next')
    Start-Sleep 1
    Picture '14-remove'
    Press (Find 'Button' 'All steps')
    Press (Find 'Button' 'Protect your big accounts')

    # Nothing is signed in here, so this only goes through the questions.
    Press (Find 'Button' 'Gmail')
    GoTo 'Are the recovery phone and email yours?'
    foreach ($i in 1..2) { Press (Part 'next'); Start-Sleep 1 }
    Press (Find 'Button' "No, or I'm not sure")
    Find 'Text' "Let's sort it out" | Out-Null
    GoTo 'Put a second lock on your email'
    Picture '15-lock'
    GoTo 'That step is done'
    Press (Find 'Button' 'All steps')
    Press (Find 'Button' 'Protect this computer')
    GoTo 'Turn down Windows tracking'
    Picture '16-tracking'
    Press (Find 'Button' 'Turn these down')
    Find 'Text' 'Tracking is turned down' 60 | Out-Null
    if ((Rules) -notmatch 'DiagnosticData') { throw 'The window did not turn down tracking' }
    Press (Find 'Button' 'All steps')
    Press (Find 'Button' 'Finish')
    GoTo 'Make your emergency card'
    Press (Find 'Button' 'Make the card')
    Find 'Text' 'Print your card' 30 | Out-Null
    Start-Sleep 5
    Picture '17-card'
    if (-not (Test-Path "$([Environment]::GetFolderPath('Desktop'))\Emergency card.html")) { throw 'No card on the desktop' }
    Press (Find 'Button' 'All steps')
    Press (Find 'Button' 'Undo what this app switched on')
    Press (Find 'Button' 'Undo everything')
    Find 'Text' 'Everything is undone' 60 | Out-Null
    if ((Rules) -ne $before) { throw 'Undo everything did not restore the earlier rules' }
    Press (Find 'Button' 'Remove this app')
    Find 'Button' 'Remove it now' | Out-Null
    Picture '18-remove'
    Press (Find 'Button' 'Remove it now')
    if (-not $app.WaitForExit(15000)) { throw 'It did not close' }
    $scratch = "$env:TEMP\CyberClutterCleaner"
    for ($i = 0; $i -lt 60 -and ((Test-Path -LiteralPath $copy) -or (Test-Path $scratch)); $i++) { Start-Sleep 1 }
    if (Test-Path -LiteralPath $copy) { throw 'The program is still there' }
    if (Test-Path $scratch) { throw 'Its temporary files are still there' }
    "The app and its temporary files were gone after $i seconds"
    if (Test-Path 'HKLM:\SOFTWARE\CyberClutterCleaner') { throw 'The undo record was left behind' }
    'The window works.'
} catch { Picture 'problem'; throw }
