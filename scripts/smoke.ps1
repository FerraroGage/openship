# Installs the app on Windows, uses it like a person would, prints a label, and updates it while it is open.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/windows.ps1"
$setup = (Resolve-Path ./OpenShip-Setup.exe).Path
$env:OPENSHIP_DATA = Join-Path $env:RUNNER_TEMP 'data'

Start-Process $setup -ArgumentList '/S' -Wait
$exe = Join-Path $env:LOCALAPPDATA 'OpenShip\openship.exe'
if (-not (Test-Path $exe)) { throw 'The installer did not install the app.' }
if (-not (Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs" -Recurse -Filter 'OpenShip*.lnk')) { throw 'It is not in the Start menu.' }
'ok   installs'

# A printer that prints into a file.
$paper = Join-Path $env:RUNNER_TEMP 'label.pdf'
Add-PrinterPort -Name $paper
Add-Printer -Name 'Label maker' -DriverName 'Microsoft Print To PDF' -PortName $paper
(New-Object -ComObject WScript.Network).SetDefaultPrinter('Label maker')

function Open-App($button = 'Settings') {
    $app = Start-Process $exe -PassThru
    foreach ($n in 1..60) {
        Start-Sleep -Milliseconds 500
        $app.Refresh()
        if ($app.HasExited) { throw "The app closed by itself with code $($app.ExitCode)." }
        if ($app.MainWindowTitle -eq 'OpenShip') {
            # The first time on a new computer, Windows can take over ten seconds to tell others what is in the window.
            $null = Find Button $button 60
            Start-Sleep -Seconds 2
            return $app
        }
    }
    throw 'The window did not come up.'
}
function Get-Printed {
    foreach ($n in 1..60) {
        Start-Sleep -Milliseconds 500
        if ((Test-Path $paper) -and (Get-Item $paper).Length -gt 1000 -and -not (Get-PrintJob -PrinterName 'Label maker')) {
            Start-Sleep -Milliseconds 500
            $bytes = [IO.File]::ReadAllBytes($paper)
            Remove-Item $paper
            $t = [Text.Encoding]::Latin1.GetString($bytes)
            # Page sizes can sit inside packed parts of the file.
            foreach ($m in [regex]::Matches($t, 'stream\r?\n')) {
                try {
                    $from = New-Object IO.MemoryStream(, $bytes)
                    $from.Position = $m.Index + $m.Length
                    $z = New-Object IO.Compression.ZLibStream($from, [IO.Compression.CompressionMode]::Decompress)
                    $t += (New-Object IO.StreamReader($z, [Text.Encoding]::Latin1)).ReadToEnd()
                } catch { }
            }
            return ([regex]::Matches($t, '/MediaBox\s*\[\s*0[.0]*\s+0[.0]*\s+([\d.]+)\s+([\d.]+)') | ForEach-Object { "$([math]::Round([double]$_.Groups[1].Value))x$([math]::Round([double]$_.Groups[2].Value))" }) -join ' '
        }
    }
    Get-PrintJob -PrinterName 'Label maker' | Format-List | Out-String | Write-Host
    throw 'Nothing came out of the printer.'
}

# The very first time, the setup is there.
$app = Open-App 'Skip setup'
Press 'Skip setup'
$null = Find Button 'Settings'
'ok   opens, and the setup can be skipped'

Press 'Products'
Press 'Add item'
Write-Into 'Name' 'Headlight switch'
Write-Into 'Part number' '7L-2204-A'
Write-Into 'Count' '4'
Write-Into 'Place' 'Garage, workbench'
Press 'Save and add another'
Write-Into 'Name' 'Socket set'
Write-Into 'Part number' 'HS-94'
Press 'Save'
$null = Find Button 'Headlight switch'
$null = Find Button 'Socket set'
Write-Into 'Search items' '7l2204a'
$null = Find Button 'Headlight switch'
if (Get-All Button | Where-Object { $_.Current.Name -eq 'Socket set' }) { throw 'The search shows too much.' }
Write-Into 'Search items' 'WH-1001{ENTER}'
$null = Find Button 'Bigger view'
'ok   adds, finds and scans'

Press 'Print label'
Press 'Print'
$size = Get-Printed
"     the label came out at $size points"
$null = Find Text '1 label sent to the printer.'
'ok   prints'

Press 'Sell on eBay'
Press 'Link eBay'
$null = Find Edit 'App ID'
Press 'Cancel'
Press 'Remove'
'ok   shows eBay'

# A shipping label, on the test page of the setup.
Press 'Settings'
Press 'Updates and data'
Press 'Run the setup again'
Press 'Start'
Press '*Label printer'
Press 'Print a test page'
$size = Get-Printed
"     the shipping label came out at $size points"
# The printer that makes PDFs has no 4 by 6 paper, so there it comes out on its Letter sheet.
if ($size -notmatch '^(288x432|612x792) ?$') { throw 'The shipping label came out wrong.' }
'ok   prints a shipping label'

# The made-up shop, picked at the end of the setup, and packed with labels that only show on the screen.
Press '*Start'
Press 'Look around in a made-up shop'
Press 'Home'
Press 'Start packing'
$null = Find Text '4 orders, all the same'
Write-Into 'Weight' '14{TAB}'
Press 'Print labels*'
$null = Find Text '4 pretend labels'
$null = Find Text 'Practice labels printed'
Press 'Next*'
$null = Find Text '2 orders, all the same'
Press 'Stop packing'
'ok   packs with made-up orders'
Press 'Turn it off'
Press 'Products'
$null = Find Button 'Headlight switch'
'ok   the own shop is back after Mockup mode'

# The firewall lets phones on the same network in.
Press 'Pack'
Press 'Link a phone'
Press 'My phone can*'
$null = Find Text 'Windows lets your phone in now*'
if (-not (netsh advfirewall firewall show rule name=OpenShip | Select-String 'LocalSubnet')) { throw 'There is no rule in the firewall.' }
Press 'Done'
'ok   lets phones through the firewall'

# The same way the app updates itself: it starts the installer and closes, and the new version opens.
Start-Process $setup -ArgumentList '/P', '/R', '/UPDATE'
$null = $app.CloseMainWindow()
$new = $null
foreach ($n in 1..120) {
    Start-Sleep -Milliseconds 500
    $new = Get-Process openship -ErrorAction SilentlyContinue | Where-Object Id -ne $app.Id | Select-Object -First 1
    if ($new) { break }
}
if (-not $new) { throw 'It did not open again after an update.' }
'ok   updates and opens again'
Start-Sleep -Seconds 3
Stop-Process $new.Id -Force
Start-Sleep -Seconds 2

$app = Open-App
Press 'Products'
$null = Find Button 'Headlight switch'
'ok   keeps the list'
$null = Get-Weight $app.Id
$null = $app.CloseMainWindow()
if (-not $app.WaitForExit(10000)) { throw 'The app does not close.' }

# With the voice files there, packing turns the voice on by itself. It still has to fit on a small computer.
New-Item -ItemType Directory -Force $env:OPENSHIP_DATA | Out-Null
Copy-Item ./voice (Join-Path $env:OPENSHIP_DATA 'voice') -Recurse -Force
$app = Open-App
Press 'Settings'
Press 'Updates and data'
Press 'Run the setup again'
Press 'Start'
Press '*Start'
Press 'Look around in a made-up shop'
Press 'Home'
Press 'Start packing'
$null = Find Text '4 orders, all the same'
Start-Sleep -Seconds 20
$mb = Get-Weight $app.Id
if ($mb -gt 512) { throw "It takes $mb MB with the voice on." }
'ok   packs with the voice in half a gigabyte'
$null = $app.CloseMainWindow()
if (-not $app.WaitForExit(10000)) { throw 'The app does not close.' }
'It works on Windows.'
