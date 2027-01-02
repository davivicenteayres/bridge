Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Bridge -Name Hand -MemberDefinition @"
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint x, uint y, uint data, UIntPtr extra);
"@
. (Join-Path $PSScriptRoot "windows-clear.ps1")
$programs = @("bridge", "bridge-host", "bridge-de-prova")

function Save-Window([string]$name) {
  $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
  $graphics.Dispose()
  $bitmap.Save((Join-Path $Shots "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
  $bitmap.Dispose()
}

function Get-Elements {
  $bridge.Refresh()
  if ($bridge.HasExited) { throw "a Bridge fechou sozinha." }
  if ($bridge.MainWindowHandle -eq [IntPtr]::Zero) { return @() }
  $window = [System.Windows.Automation.AutomationElement]::FromHandle($bridge.MainWindowHandle)
  return @($window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition))
}

function Get-Words {
  foreach ($element in @(Get-Elements)) {
    try { $element.Current.Name } catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
}

function Wait-Until([string]$what, [scriptblock]$ready) {
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  while ($clock.Elapsed.TotalSeconds -lt $LoadSeconds) {
    if (& $ready) { return }
    Start-Sleep -Milliseconds 400
  }
  $seen = if ($null -eq $bridge) { "a Bridge ainda não abriu" } else { @(Get-Words | Where-Object { $_ }) -join " | " }
  throw "$what não aconteceu em $LoadSeconds s. O que a janela diz: $seen"
}

function Test-Says([string]$text) { return @(Get-Words | Where-Object { $_ -and $_.Contains($text) }).Count -gt 0 }
function Wait-Says([string]$text) { Wait-Until "a janela dizer '$text'" { Test-Says $text } }
function Wait-Gone([string]$text) { Wait-Until "'$text' sair da janela" { (Test-Says "Agentes") -and -not (Test-Says $text) } }

function Find-Button([string]$name, [switch]$Starts, [switch]$Last) {
  $found = $null
  foreach ($element in @(Get-Elements)) {
    try {
      $said = "$($element.Current.Name)".Trim()
      $same = if ($Starts) { $said.StartsWith($name, [StringComparison]::Ordinal) } else { $said -ceq $name }
      if (-not $same -or -not $element.Current.IsEnabled) { continue }
      foreach ($kind in @([System.Windows.Automation.InvokePattern], [System.Windows.Automation.TogglePattern], [System.Windows.Automation.SelectionItemPattern], [System.Windows.Automation.ExpandCollapsePattern])) {
        $press = $null
        if ($element.TryGetCurrentPattern($kind::Pattern, [ref]$press)) { if (-not $Last) { return $press }; $found = $press; break }
      }
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
  return $found
}

function Push-Mouse([double]$x, [double]$y) {
  $null = [Bridge.Hand]::SetCursorPos([int]$x, [int]$y)
  Start-Sleep -Milliseconds 200
  foreach ($flag in 2, 4) { [Bridge.Hand]::mouse_event($flag, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100 }
}

function Push-Button([string]$name, [switch]$Starts, [switch]$Last) {
  $script:press = $null
  Wait-Until "haver o botão '$name' aceso" { $script:press = Find-Button $name -Starts:$Starts -Last:$Last; $null -ne $script:press }
  if ($script:press -is [System.Windows.Automation.InvokePattern]) { $script:press.Invoke() }
  elseif ($script:press -is [System.Windows.Automation.TogglePattern]) { $script:press.Toggle() }
  elseif ($script:press -is [System.Windows.Automation.ExpandCollapsePattern]) { $script:press.Expand() }
  else { $script:press.Select() }
}

function Find-Field([string]$name) {
  foreach ($element in @(Get-Elements)) {
    try {
      $value = $null
      if ($element.Current.Name -ceq $name -and $element.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit -and $element.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$value)) { return $value }
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
  return $null
}

function Set-Field([string]$name, [string]$text) {
  $script:field = $null
  Wait-Until "haver o campo '$name'" { $script:field = Find-Field $name; $null -ne $script:field }
  $script:field.SetValue($text)
  Wait-Field $name $text
}

function Wait-Field([string]$name, [string]$text) {
  Wait-Until "o campo '$name' ter '$text'" { $now = Find-Field $name; $null -ne $now -and $now.Current.Value -ceq $text }
}

function Get-Agents {
  $said = & $claude agents --json --all
  if ($LASTEXITCODE -ne 0) { throw "o claude imitado saiu com $LASTEXITCODE." }
  return @($said | Out-String | ConvertFrom-Json)
}

function Assert-Count([int]$want, [string]$why) {
  $there = @(Get-Agents).Count
  if ($there -ne $want) { throw "$why Devia haver $want agente(s), e há $there." }
}

function Open-Bridge {
  $script:bridge = Start-Process -FilePath $App -PassThru
  $null = $script:bridge.Handle
  Wait-Until "a janela abrir" { @(Get-Words | Where-Object { $_ }).Count -gt 3 }
  Clear-OtherWindows $script:bridge.Id
}

function Stop-Bridge {
  Get-Process -Name $programs -ErrorAction SilentlyContinue | Stop-Process -Force
  Wait-Until "a Bridge sair" { $null -eq (Get-Process -Name $programs -ErrorAction SilentlyContinue) }
}
