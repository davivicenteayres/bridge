param([Parameter(Mandatory)][string]$App, [Parameter(Mandatory)][string]$Shots, [ValidateSet("padrao", "maximo")][string]$Size = "padrao", [int]$LoadSeconds = 50)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "abre a Bridge dezenas de vezes à frente de tudo: só corre no CI." }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
. (Join-Path $PSScriptRoot "windows-clear.ps1")
New-Item -ItemType Directory -Force -Path $Shots | Out-Null
$App = (Resolve-Path -LiteralPath $App).Path
$Shots = (Resolve-Path -LiteralPath $Shots).Path
$finder = Join-Path $PSScriptRoot "find-portuguese.py"
$smoke = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot "smoke-tauri.ps1"))
$env:PYTHONUTF8 = "1"

$screens = [ordered]@{}
foreach ($section in @("agents", "bridge", "presets", "history", "settings")) { $screens[$section] = @("--section", $section) }
foreach ($place in @("appearance-light", "erase")) { $screens["settings-$place"] = @("--section", "settings", "--demo-scroll-to", $place) }
foreach ($match in [regex]::Matches($smoke, '@\{ Word = "(\w+)"([^}]*)\}')) {
  $word = $match.Groups[1].Value
  $section = if ($match.Groups[2].Value -match 'Section = "(\w+)"') { $Matches[1] } else { "bridge" }
  $screens["computer-$word"] = @("--section", $section, "--demo-computer", $word)
}
foreach ($flag in @("new-session", "ready", "menu", "ask", "start", "approval-agent")) { $screens["agents-$flag"] = @("--section", "agents", "--demo-$flag") }
foreach ($flag in @("names", "approval", "approval-message", "shared-folder", "fail", "stuck", "free")) { $screens["bridge-$flag"] = @("--section", "bridge", "--demo-$flag") }
foreach ($part in @("login", "film")) { $screens["first-$part"] = @("--demo-first-open", $part) }
if ($screens.Count -lt 50) { throw "esperava pelo menos 50 telas, e li $($screens.Count) do smoke." }

function Get-Words([System.Diagnostics.Process]$bridge) {
  $bridge.Refresh()
  if ($bridge.HasExited) { throw "a Bridge fechou sozinha." }
  if ($bridge.MainWindowHandle -eq [IntPtr]::Zero) { return @() }
  $window = [System.Windows.Automation.AutomationElement]::FromHandle($bridge.MainWindowHandle)
  foreach ($element in @($window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition))) {
    try {
      "$($element.Current.Name)" -replace '\s+', ' '
      "$($element.Current.HelpText)" -replace '\s+', ' '
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
}

function Save-Window([string]$name) {
  $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
  $graphics.Dispose()
  $bitmap.Save((Join-Path $Shots "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
  $bitmap.Dispose()
}

$wrong = @()
$cleared = $false
foreach ($name in $screens.Keys) {
  $options = @("--demo", "--demo-language", "en", "--demo-light", "--demo-text-size", $Size) + $screens[$name]
  $bridge = Start-Process -FilePath $App -ArgumentList $options -PassThru
  $null = $bridge.Handle
  try {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $before = ""
    $words = @()
    while ($clock.Elapsed.TotalSeconds -lt $LoadSeconds) {
      Start-Sleep -Milliseconds 1200
      $words = @(Get-Words $bridge | Where-Object { $_.Trim() } | Select-Object -Unique)
      $now = $words -join "`n"
      if ($words.Count -ge 12 -and $now -ceq $before) { break }
      $before = $now
    }
    if (-not $cleared) { Clear-OtherWindows $bridge.Id; $cleared = $true }
    Save-Window "en-$Size-$name"
    $file = Join-Path $Shots "en-$Size-$name.txt"
    [System.IO.File]::WriteAllLines($file, [string[]]$words)
    $said = @(& python $finder $name $file 2>&1 | ForEach-Object { "$_" })
    if ($LASTEXITCODE -ne 0) { $wrong += $said }
    Write-Host "english-windows: $name, $($words.Count) textos, $(if ($LASTEXITCODE -eq 0) { 'nenhum em português' } else { "$($said.Count) a ver" })"
  }
  finally {
    if (-not $bridge.HasExited) { & taskkill /PID $bridge.Id /T /F | Out-Null }
  }
}
$global:LASTEXITCODE = 0
if ($wrong.Count -gt 0) {
  $wrong | Sort-Object -Unique | ForEach-Object { Write-Host "  $_" }
  throw "em inglês, $($wrong.Count) textos da demonstração ainda têm português."
}
Write-Host "english-windows: $($screens.Count) telas da demonstração em inglês ($Size), nenhuma com português."
