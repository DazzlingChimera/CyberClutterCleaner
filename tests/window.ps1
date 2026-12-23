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
function Press($button) { $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
function Picture($name) {
    $b = [Windows.Forms.SystemInformation]::VirtualScreen
    $img = New-Object Drawing.Bitmap $b.Width, $b.Height
    [Drawing.Graphics]::FromImage($img).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
    $img.Save("$pwd/results/$name.png")
    $img.Save("$pwd/results/$name.jpg", [Drawing.Imaging.ImageFormat]::Jpeg)
    "PICTURE $name $([Convert]::ToBase64String([IO.File]::ReadAllBytes("$pwd/results/$name.jpg")))"
}

try {
    $start = Find 'Button' 'Start the check'
    Picture '1-start'
    $time = Measure-Command { Press $start; Find 'Button' 'Check again' | Out-Null; Find 'Button' 'Copy results' | Out-Null }
    "Results showed after $([math]::Round($time.TotalSeconds, 1)) seconds"
    Start-Sleep 1
    Picture '2-results'
    Press (Find 'Button' 'Copy results')
    Start-Sleep 1
    $copied = Get-Clipboard -Raw
    $copied
    $lines = @($copied -split "`r?`n" | Where-Object { $_ })
    if ($lines.Count -ne 10) { throw "Expected 10 results, got $($lines.Count)" }
    Press (Find 'Button' 'Close')
    if (-not $app.WaitForExit(10000)) { throw 'Close did not close the program' }
    'The window works.'
} catch { Picture 'problem'; throw }
