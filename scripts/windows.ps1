# Finds and presses things in the app's window the way a screen reader would, so the app itself needs no test switches.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
$UI = [Windows.Automation.AutomationElement]
$Types = [Windows.Automation.ControlType]

function Get-Window {
    $c = New-Object Windows.Automation.PropertyCondition($UI::NameProperty, 'OpenShip')
    $UI::RootElement.FindFirst('Children', $c)
}
function Get-All($type) {
    $w = Get-Window
    if (-not $w) { return }
    foreach ($t in $type) {
        $w.FindAll('Descendants', (New-Object Windows.Automation.PropertyCondition($UI::ControlTypeProperty, $Types::$t)))
    }
}
function Find($type, $name, $seconds = 10) {
    foreach ($n in 1..($seconds * 4)) {
        $e = Get-All $type | Where-Object { $_.Current.Name -like $name -and $_.Current.IsEnabled } | Select-Object -Last 1
        if ($e) { return $e }
        Start-Sleep -Milliseconds 250
    }
    throw "There is no $type called '$name'. There is: $((Get-All $type | ForEach-Object { $_.Current.Name }) -join ' / ')"
}
function Press($name) {
    (Find Button $name).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 500
}
function Write-Into($name, $text) {
    (Find Edit, ComboBox $name).SetFocus()
    Start-Sleep -Milliseconds 200
    [Windows.Forms.SendKeys]::SendWait('^a{DEL}' + $text)
    Start-Sleep -Milliseconds 400
}
function Test-Same($what, $got, $want) {
    if ("$got" -ne "$want") { throw "$what is '$got', not '$want'." }
    "ok   $what"
}
# Each item in the table as name|part number|place|count.
function Get-Rows {
    $table = Get-All Table | Select-Object -First 1
    $kids = $table.FindAll('Children', [Windows.Automation.Condition]::TrueCondition) | Select-Object -Skip 1
    ($kids | ForEach-Object {
        ($_.FindAll('Children', [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }) -join '|'
    }) -join ' / '
}

# How much memory the app has for itself, together with the browser parts that show its screens, and how busy it is.
function Get-Weight($id, $seconds = 10) {
    $all = Get-CimInstance Win32_Process
    $own = @($id)
    do { $n = $own.Count; $own = @($own + ($all | Where-Object { $own -contains $_.ParentProcessId }).ProcessId | Select-Object -Unique) } while ($own.Count -gt $n)
    $a = Get-Process -Id $own -ErrorAction SilentlyContinue
    $used = ($a | Measure-Object -Property CPU -Sum).Sum
    Start-Sleep -Seconds $seconds
    $a = Get-Process -Id $own -ErrorAction SilentlyContinue
    $cpu = (($a | Measure-Object -Property CPU -Sum).Sum - $used) / $seconds / 2 * 100
    $mine = (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $own -contains $_.IDProcess } | Measure-Object -Property WorkingSetPrivate -Sum).Sum / 1MB
    foreach ($p in $a) { Write-Host ('     {0,-18} {1,5:n0} MB' -f $p.ProcessName, ($p.PrivateMemorySize64 / 1MB)) }
    Write-Host ('     {0:n0} MB of its own in use, {1:n1}% of two cores' -f $mine, $cpu)
    return [math]::Round($mine)
}
