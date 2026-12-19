$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "windows-clear.ps1")
$failed = 0
$title = "bridge-windows-clear-$PID"
$inCi = $env:GITHUB_ACTIONS -eq "true"
$show = "Add-Type -AssemblyName System.Windows.Forms; `$form = New-Object System.Windows.Forms.Form; `$form.Text = '$title'; `$form.StartPosition = 'Manual'; `$form.SetBounds(200, 200, 420, 300); [void]`$form.ShowDialog()"
$encoded = [Convert]::ToBase64String([System.Text.Encoding]::Unicode.GetBytes($show))
$helper = Start-Process pwsh -ArgumentList @("-NoProfile", "-EncodedCommand", $encoded) -PassThru

function Find-Helper {
  $mine = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $helper.Id)
  $named = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $title)
  return [System.Windows.Automation.AutomationElement]::RootElement.FindFirst([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.AndCondition]::new($mine, $named))
}

function Get-State([System.Windows.Automation.AutomationElement]$window) {
  $pattern = $null
  if ($window.TryGetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern, [ref]$pattern)) { return $pattern.Current.WindowVisualState }
  return $null
}

function Test-Case([string]$What, [bool]$Ok, [string]$Said) {
  if (-not $Ok) {
    Write-Output "  - $What. O que o Clear-OtherWindows disse:`n$Said"
    $script:failed++
  }
}

try {
  $window = $null
  for ($i = 0; $i -lt 40 -and $null -eq $window; $i++) {
    Start-Sleep -Milliseconds 250
    $window = Find-Helper
  }
  if ($null -eq $window) { throw "test-windows-clear: a janela de teste '$title' não apareceu em 10 s." }

  $before = $window.Current.BoundingRectangle
  Remove-Item Env:GITHUB_ACTIONS -ErrorAction SilentlyContinue
  $said = Clear-OtherWindows $PID 6>&1 | Out-String
  Start-Sleep -Milliseconds 500
  Test-Case "sem o GITHUB_ACTIONS, a janela de teste devia ficar Normal, e está $(Get-State $window)" ((Get-State $window) -eq [System.Windows.Automation.WindowVisualState]::Normal) $said
  Test-Case "sem o GITHUB_ACTIONS, a janela de teste devia ficar em $before, e está em $($window.Current.BoundingRectangle)" ($before.Equals($window.Current.BoundingRectangle)) $said
  Test-Case "sem o GITHUB_ACTIONS, o log devia dizer que a janela de teste ficou onde estava" ($said.Contains("'$title'") -and $said.Contains("ficou onde estava, porque fora do CI")) $said

  if ($inCi) {
    $env:GITHUB_ACTIONS = "true"
    $said = Clear-OtherWindows $PID 6>&1 | Out-String
    Start-Sleep -Milliseconds 500
    Test-Case "com GITHUB_ACTIONS=true, a janela de teste devia ser minimizada, e está $(Get-State $window)" ((Get-State $window) -eq [System.Windows.Automation.WindowVisualState]::Minimized) $said
    Test-Case "com GITHUB_ACTIONS=true, o log devia dizer que a janela de teste foi minimizada" ($said.Contains("'$title'") -and $said.Contains(": minimizada.")) $said
  }
  else {
    Write-Output "test-windows-clear: fora do CI, a metade com GITHUB_ACTIONS=true não roda, porque ela minimiza as janelas de quem roda."
  }
}
finally {
  if ($inCi) { $env:GITHUB_ACTIONS = "true" } else { Remove-Item Env:GITHUB_ACTIONS -ErrorAction SilentlyContinue }
  if (-not $helper.HasExited) { Stop-Process -Id $helper.Id -Force }
}

if ($failed -gt 0) {
  Write-Output "test-windows-clear: $failed caso(s) errado(s)."
  exit 1
}
Write-Output "test-windows-clear: sem o GITHUB_ACTIONS, a limpeza das janelas só diz no log o que viu; com ele, minimiza."
