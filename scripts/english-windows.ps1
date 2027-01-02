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
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$port = 9333
$policy = "HKLM:\Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
New-Item -Path $policy -Force | Out-Null
New-ItemProperty -Path $policy -Name "bridge.exe" -Value "--remote-debugging-port=$port" -Force | Out-Null
$page = Join-Path (Split-Path $PSScriptRoot -Parent) "tauri\tools\page.ts"
$planted = "Esquecer este computador para sempre"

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
$screens["tray-ask"] = @("--demo-tray-ask")
foreach ($part in @(@("login", "login", "7"), @("waiting", "waiting", "6"), @("pairing", "film", "5.5"), @("agent", "film", "17"), @("welcome", "film", "24"))) {
  $screens["first-$($part[0])"] = @("--demo-first-open", $part[1], "--demo-first-open-at", $part[2])
}
$presses = [ordered]@{
  "erase-ask" = @("settings", "Erase…")
  "erase-refused" = @("settings", "Erase…", "Erase")
  "folder-add" = @("settings", "Add folder…")
  "folder-forget" = @("settings", "Forget")
  "message-mac" = @("agents", "Send a message to agent web-server-exp")
  "stop-mac" = @("agents", "Stop agent web-server-exp on Mac")
  "preset-delete" = @("presets", "Duplicate", "Delete")
  "preset-leave" = @("presets", "low", "Agents")
  "pause-all" = @("bridge", "Pause all")
}
foreach ($name in $presses.Keys) { $screens["pressed-$name"] = @("--section", $presses[$name][0]) }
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

function Wait-Words([System.Diagnostics.Process]$bridge) {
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
  return $words
}

function Invoke-Page([string[]]$asked) {
  $said = @(& bun $page $port @asked 2>&1 | ForEach-Object { "$_" })
  if ($LASTEXITCODE -ne 0) { throw "a página não fez '$($asked -join ' ')': $($said -join ' ')" }
  return $said
}

function Test-Screen([string]$name, [System.Diagnostics.Process]$bridge, [string[]]$words) {
  Save-Window "en-$Size-$name"
  $file = Join-Path $Shots "en-$Size-$name.txt"
  [System.IO.File]::WriteAllLines($file, $words)
  $cut = Join-Path $Shots "en-$Size-$name.cut.txt"
  [System.IO.File]::WriteAllLines($cut, [string[]]@(Invoke-Page @("cut")))
  $said = @(& python $finder $name $file $cut 2>&1 | ForEach-Object { "$_" })
  Write-Host "english-windows: $name, $($words.Count) textos, $(if ($LASTEXITCODE -eq 0) { 'nenhum em português nem cortado' } else { "$($said.Count) a ver" })"
  if ($LASTEXITCODE -ne 0) { return $said }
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
    $words = @(Wait-Words $bridge)
    if (-not $cleared) { Clear-OtherWindows $bridge.Id; $cleared = $true }
    if ($name.StartsWith("pressed-")) {
      $steps = $presses[$name.Substring(8)]
      $null = Invoke-Page (@("press") + $steps[1..($steps.Count - 1)])
      $words = @(Wait-Words $bridge)
    }
    $wrong += @(Test-Screen $name $bridge $words)
    if ($name -eq "agents") {
      $null = Invoke-Page @("spoil", $planted)
      $caught = @(Test-Screen "counterproof" $bridge @(Wait-Words $bridge))
      foreach ($need in @("português", "cortado")) {
        if (@($caught | Where-Object { $_.Contains($planted) -and $_.Contains($need) }).Count -eq 0) { throw "pus '$planted' num botão apertado, e a prova não o deu por $($need): $($caught -join ' | ')" }
      }
      Write-Host "english-windows: a frase em português posta de propósito foi apanhada, e cortada também."
    }
  }
  catch { $wrong += "$($name): $($_.Exception.Message)" }
  finally {
    if (-not $bridge.HasExited) { & taskkill /PID $bridge.Id /T /F | Out-Null }
  }
}
Remove-Item -LiteralPath $policy -Recurse -Force
$global:LASTEXITCODE = 0
if ($wrong.Count -gt 0) {
  $wrong | Sort-Object -Unique | ForEach-Object { Write-Host "  $_" }
  throw "em inglês, $($wrong.Count) coisas a ver nas telas da demonstração ($Size): português, texto cortado ou tela que não abriu."
}
Write-Host "english-windows: $($screens.Count) telas da demonstração em inglês ($Size), nenhuma com português nem texto cortado."
