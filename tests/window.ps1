# Presses the real buttons in the real window, the way a screen reader would, and saves pictures.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
New-Item -ItemType Directory -Force results | Out-Null
$ui = [Windows.Automation.AutomationElement]
$all = [Windows.Automation.TreeScope]::Descendants
$app = Start-Process (Resolve-Path out/CyberClutterCleaner.exe) -PassThru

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
function Press($button) {
    $pattern = $null
    # Buttons that show and hide something are expanded instead of pressed.
    if ($button.TryGetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$pattern)) { $pattern.Expand() }
    else { $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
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
    Press (Find 'Button' 'Close')
    if (-not $app.WaitForExit(10000)) { throw 'Close did not close the program' }
    'The window works.'
} catch { Picture 'problem'; throw }
