# Goes through the installer's own window like a person would, on a PC where smoke.ps1 has just run, and takes pictures
# of it and of the app. A picture that can't be taken is only mentioned.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/windows.ps1"
Add-Type -AssemblyName System.Drawing
$setup = (Resolve-Path ./OpenShip-Setup.exe).Path
$place = Join-Path $env:LOCALAPPDATA 'OpenShip'
$exe = Join-Path $place 'openship.exe'
$env:OPENSHIP_DATA = Join-Path $env:RUNNER_TEMP 'data'
$pictures = (New-Item ./pictures -ItemType Directory -Force).FullName
try { Set-DisplayResolution -Width 1600 -Height 1200 -Force | Out-Null } catch { "     the screen stays as it is: $_" }

# The two windows have different names.
$Title = 'OpenShip Setup'
function Get-Window {
    $UI::RootElement.FindFirst('Children', (New-Object Windows.Automation.PropertyCondition($UI::NameProperty, $Title)))
}
function Save-Picture($name) {
    try {
        $w = Get-Window
        try { $w.SetFocus() } catch { }
        $r = $w.Current.BoundingRectangle
        $b = New-Object Drawing.Bitmap([int]$r.Width, [int]$r.Height)
        $g = [Drawing.Graphics]::FromImage($b)
        $g.CopyFromScreen([int]$r.X, [int]$r.Y, 0, 0, $b.Size)
        $b.Save((Join-Path $pictures "$name.png"))
        $g.Dispose(); $b.Dispose()
    } catch { Write-Host "     no picture of ${name}: $_" }
}
function Switch-Box($name) {
    (Find CheckBox $name).GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle()
    Start-Sleep -Milliseconds 200
}
function Has($type, $name) {
    [bool](Get-All $type | Where-Object { $_.Current.Name -like $name })
}
function Wait-For($what, $seconds, [scriptblock]$test) {
    foreach ($n in 1..($seconds * 4)) {
        if (& $test) { return }
        Start-Sleep -Milliseconds 250
    }
    throw $what
}
# Waits until the installer is done, taking pictures on the way.
function Wait-Done($name) {
    $seen = @()
    foreach ($n in 1..400) {
        if (Has Button 'Open OpenShip') { "     it showed $(($seen | Select-Object -Unique) -join ', ') percent"; return }
        if (Has Button 'Try again') {
            Save-Picture "$name-failed"
            throw "The installer says: $((Get-All Text | ForEach-Object { $_.Current.Name }) -join ' ')"
        }
        if ($name -and $n -le 25) { Save-Picture ('{0}-{1:d2}' -f $name, $n) }
        try { $seen += (Get-All ProgressBar | Select-Object -First 1).GetCurrentPattern([Windows.Automation.RangeValuePattern]::Pattern).Current.Value } catch { }
        Start-Sleep -Milliseconds 300
    }
    Save-Picture "$name-late"
    throw "The installer didn't finish. It shows: $((Get-All Text | ForEach-Object { $_.Current.Name }) -join ' ')"
}

# Start with nothing: the app goes, and its own uninstaller is tried on the way.
Get-Process openship -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 1
Start-Process "$place\uninstall.exe" -ArgumentList '/S' -Wait
Wait-For 'The app is still there after removing it.' 60 { -not (Test-Path $exe) -and -not (Test-Path "$place\uninstall.exe") }
'ok   removes'

# A stand-in for the first version, which was called Test 1. Its uninstaller only takes away its entry.
$apps = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$old = New-Item (Join-Path $env:LOCALAPPDATA 'Test 1') -ItemType Directory -Force
$code = 'class P { static void Main(string[] a) { if (a.Length == 1 && a[0] == "/S") Microsoft.Win32.Registry.CurrentUser.DeleteSubKeyTree(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\Test 1"); } }'
$code | Set-Content (Join-Path $env:RUNNER_TEMP 'old.cs')
powershell.exe -NoProfile -Command "Add-Type -Path '$env:RUNNER_TEMP\old.cs' -OutputAssembly '$old\uninstall.exe' -OutputType ConsoleApplication"
$null = New-Item "$apps\Test 1" -Force
Set-ItemProperty "$apps\Test 1" DisplayName 'Test 1'
Set-ItemProperty "$apps\Test 1" MainBinaryName 'test-1.exe'
Set-ItemProperty "$apps\Test 1" UninstallString "`"$old\uninstall.exe`""

$run = Start-Process $setup -PassThru
$null = Find Button 'Install' 90
Start-Sleep -Seconds 1
Save-Picture '1-start'
# A button that opens something is not "pressed" for a screen reader, it is opened.
(Find Button 'Options').GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern).Expand()
Start-Sleep -Milliseconds 500
Switch-Box 'Put it on the desktop'
Switch-Box 'Open OpenShip when Windows starts'
Switch-Box 'Also remove Test 1*'
Save-Picture '2-options'
Press 'Install'
Wait-Done '3-work'
Save-Picture '4-done'
# It also opens the app by itself after a few seconds, so the button may be gone by now.
try { Press 'Open OpenShip' } catch { }

$Title = 'OpenShip'
Wait-For 'The app did not open.' 60 { Get-Process openship -ErrorAction SilentlyContinue | Where-Object MainWindowTitle -eq 'OpenShip' }
Wait-For 'The app stays empty.' 60 { (Has Button 'Settings') -or (Has Button 'Skip setup') }
if (-not $run.WaitForExit(30000)) { throw 'The installer stays open.' }
if (-not (Test-Path $exe)) { throw 'The installer did not install the app.' }
if (Test-Path (Join-Path ([Environment]::GetFolderPath('Desktop')) 'OpenShip.lnk')) { throw 'It is on the desktop, which was not picked.' }
if (-not (Test-Path (Join-Path ([Environment]::GetFolderPath('Programs')) 'OpenShip.lnk'))) { throw 'It is not in the Start menu.' }
if ((Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').OpenShip -ne "`"$exe`"") { throw 'It does not start with Windows.' }
if (Test-Path "$apps\Test 1") { throw 'Test 1 is still there.' }
'ok   installs with the window, as picked, and opens the app'

# Pictures of the app.
try {
    Start-Sleep -Seconds 2
    if (Has Button 'Skip setup') {
        Save-Picture 'app-first'
        Press 'Skip setup'
        Start-Sleep -Seconds 1
    }
    foreach ($s in 'Home', 'Pack', 'Settings') {
        Press "$s*"
        Start-Sleep -Milliseconds 1200
        Save-Picture "app-$($s.ToLower())"
    }
} catch { Write-Host "     not every picture of the app: $_" }

# Once more, over the open app.
$Title = 'OpenShip Setup'
$run = Start-Process $setup -PassThru
$null = Find Button 'Install again' 60
Press 'Install again'
$null = Find Button 'Close it and go on' 20
Save-Picture '5-open'
Press 'Close it and go on'
Wait-Done ''
if (Get-Process openship -ErrorAction SilentlyContinue) { throw 'It did not close the app.' }
Press 'Not now'
if (-not $run.WaitForExit(30000)) { throw 'The installer stays open.' }
$left = Get-ChildItem $env:TEMP -Filter 'OpenShip-setup-*'
if ($left) { "     left behind: $($left.Name -join ', ')" }
'ok   closes the open app and installs over it'
'The installer works on Windows.'
