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
function TickLike($name) {
    # A box's name holds its explanation too.
    $boxes = New-Object Windows.Automation.PropertyCondition($ui::ControlTypeProperty, [Windows.Automation.ControlType]::CheckBox)
    for ($i = 0; $i -lt 40; $i++) {
        $box = $ui::FromHandle($app.MainWindowHandle).FindAll($all, $boxes) | Where-Object { $_.Current.Name -like $name } | Select-Object -First 1
        if ($box) { return $box.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle() }
        Start-Sleep -Milliseconds 300
    }
    throw "Never saw the box $name"
}
function Picture($name) {
    $b = [Windows.Forms.SystemInformation]::VirtualScreen
    $img = New-Object Drawing.Bitmap $b.Width, $b.Height
    [Drawing.Graphics]::FromImage($img).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
    $img.Save("$pwd/results/$name.png")
}

try {
    $start = Find 'Button' 'Start the check'
    Picture '1-start'
    $time = Measure-Command { Press $start; Find 'Button' 'Check again' | Out-Null; Find 'Button' 'Copy results' | Out-Null }
    "Results showed after $([math]::Round($time.TotalSeconds, 1)) seconds"
    Start-Sleep 1
    Picture '2-results'
    Press (Find 'Button' "Show me how: We didn't find a password manager")
    Find 'Button' "Open Bitwarden's site" | Out-Null
    Picture '3-steps'
    Press (Find 'Button' 'Copy results')
    Start-Sleep 1
    $copied = Get-Clipboard -Raw
    $copied
    $lines = @($copied -split "`r?`n" | Where-Object { $_ })
    if ($lines.Count -ne 10) { throw "Expected 10 results, got $($lines.Count)" }

    # The Firefox screen, all the way through and back.
    $rules = 'HKLM\SOFTWARE\Policies'
    function Rules { (& reg query $rules /s) -join "`n" }
    $before = Rules
    Press (Find 'Button' 'Set up Firefox')
    Find 'Button' 'Back' | Out-Null
    Start-Sleep 1
    Picture '4-firefox'
    $go = try { Find 'Button' 'Set up Firefox' 3 } catch { Find 'Button' 'Install and set up Firefox' 3 }
    Press $go
    $undo = Find 'Button' 'Undo the ticked ones' 600
    Start-Sleep 1
    Picture '5-firefox-done'
    if ((Rules) -notmatch 'dns.quad9.net') { throw 'The window did not change the settings' }
    Press $undo
    Find 'Text' 'Undone' 60 | Out-Null
    Picture '6-undone'
    if ((Rules) -ne $before) { throw 'Undo did not restore the earlier rules' }
    if (Test-Path 'HKLM:\SOFTWARE\CyberClutterCleaner') { throw 'The undo record was left behind' }

    # Bitwarden and the password move. The passwords are made up, and tests/passwords.py checks that none is left anywhere.
    $file = "$env:USERPROFILE\Downloads\Window test passwords.csv"
    Copy-Item tests/made-up-passwords.csv $file
    Press (Find 'Button' 'Back')
    Press (Find 'Button' 'Set up Bitwarden')
    $next = Find 'Button' 'Next: move your passwords'
    if ($next.Current.IsEnabled) { throw 'It let someone go on without a way back in' }
    Start-Sleep 1
    Picture '7-bitwarden'
    foreach ($t in 'Two-step login is on*', 'My master password*', 'I can get into my email*') { TickLike $t }
    Press (Find 'Button' 'Next: move your passwords')
    $choose = Find 'Button' 'Choose the file'
    Start-Sleep 1
    Picture '8-move'
    Press $choose
    ChooseFile 'Choose the password file' $file
    Find 'Text' '7 logins found' 90 | Out-Null
    Start-Sleep 1
    Picture '10-found'
    $delete = Find 'Button' 'Delete the password file'
    if ($delete.Current.IsEnabled) { throw 'It offered to delete before the logins were in Bitwarden' }
    Press (Find 'Button' 'Close')
    Start-Sleep 2
    $app.Refresh()
    if ($app.HasExited) { throw 'It closed without mentioning the password file' }
    if (-not (Test-Path $file)) { throw 'The file went too early' }
    TickLike 'I can see my logins*'
    Press (Find 'Button' 'Delete the password file')
    Find 'Text' 'The file is deleted' 30 | Out-Null
    if (Test-Path $file) { throw 'The password file is still there' }
    Start-Sleep 1
    Picture '11-deleted'
    Press (Find 'Button' 'Save my to-do list')
    Find 'Button' 'Open the list' 120 | Out-Null
    Picture '12-saved'
    if (-not (Test-Path "$([Environment]::GetFolderPath('Desktop'))\Password to-do list.html")) { throw 'No list on the desktop' }
    Press (Find 'Button' 'Open the list')
    Start-Sleep 8
    Picture '13-list'

    # The big accounts. Nothing is signed in here, so this only goes through the questions.
    Press (Find 'Button' 'Next: protect your big accounts')
    Press (Find 'Button' 'Start with my email')
    Press (Find 'Button' "No, or I'm not sure")
    Press (Find 'Button' "I've sorted it out")
    foreach ($b in 'Yes, both are mine', 'Yes, nothing strange there', 'Yes, I know them all') { Press (Find 'Button' $b) }
    $next = Find 'Button' 'Next: your other big accounts'
    if ($next.Current.IsEnabled) { throw 'It let someone go on without a second way in' }
    Picture '14-lock'
    foreach ($t in 'My email has its own password*', 'Two-step login is on*', 'I have a second way in*') { TickLike $t }
    Press (Find 'Button' 'Next: your other big accounts')
    Press (Find 'Button' 'Next: protect this computer')
    Find 'Button' 'Next: turn down tracking' | Out-Null
    Start-Sleep 1
    Picture '15-computer'
    Press (Find 'Button' 'Next: turn down tracking')
    $down = Find 'Button' 'Turn down the ticked ones'
    Start-Sleep 1
    Picture '16-tracking'
    Press $down
    Press (Find 'Button' 'Next: finish' 60)
    if ((Rules) -notmatch 'DiagnosticData') { throw 'The window did not turn down tracking' }
    Press (Find 'Button' 'Make the card' 60)
    Start-Sleep 6
    Picture '17-card'
    if (-not (Test-Path "$([Environment]::GetFolderPath('Desktop'))\Emergency card.html")) { throw 'No card on the desktop' }
    Press (Find 'Button' 'Undo everything')
    Press (Find 'Button' 'Finish' 60)
    if ((Rules) -ne $before) { throw 'Undo everything did not restore the earlier rules' }
    Press (Find 'Button' 'Remove this app' 60)
    Start-Sleep 1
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
