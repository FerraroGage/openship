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
