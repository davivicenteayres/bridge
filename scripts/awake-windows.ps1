param([Parameter(Mandatory)][string]$App, [Parameter(Mandatory)][string]$FakeHost, [Parameter(Mandatory)][string]$Shots, [int]$LoadSeconds = 60)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "abre a Bridge e pergunta ao Windows quem o segura acordado: só corre no CI." }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
. (Join-Path $PSScriptRoot "windows-clear.ps1")
New-Item -ItemType Directory -Force -Path $Shots | Out-Null
$Shots = (Resolve-Path -LiteralPath $Shots).Path
$work = Join-Path ([System.IO.Path]::GetTempPath()) "kb-awake-$PID"
New-Item -ItemType Directory -Force -Path $work | Out-Null
Copy-Item -LiteralPath $App -Destination (Join-Path $work "bridge.exe")
Copy-Item -LiteralPath $FakeHost -Destination (Join-Path $work "bridge-host.exe")
$data = Join-Path $env:APPDATA "KiwiBridge"
$log = Join-Path $env:LOCALAPPDATA "Bridge\Logs\bridge.log"
$told = Join-Path $work "guests"
$lid = "fechar a tampa, ele dorme"
$reason = "de outro computador"
$bridge = $null
$step = "preparar"

function Start-Step([string]$what) {
  $script:step = $what
  Write-Host "awake-windows: $what"
}

function Get-Words {
  $bridge.Refresh()
  if ($bridge.HasExited) { throw "a Bridge fechou sozinha." }
  if ($bridge.MainWindowHandle -eq [IntPtr]::Zero) { return @() }
  $window = [System.Windows.Automation.AutomationElement]::FromHandle($bridge.MainWindowHandle)
  foreach ($element in @($window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition))) {
    try { "$($element.Current.Name)" } catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
}

function Test-Says([string]$text) { return @(Get-Words | Where-Object { $_.Contains($text) }).Count -gt 0 }

function Test-Held {
  $all = (& powercfg /requests | Out-String)
  if ($LASTEXITCODE -ne 0) { throw "o powercfg não respondeu: $all" }
  return $all.Contains($reason)
}

function Wait-Until([string]$what, [scriptblock]$ready) {
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  while ($clock.Elapsed.TotalSeconds -lt $LoadSeconds) {
    if (& $ready) { return }
    Start-Sleep -Milliseconds 500
  }
  throw "$what não aconteceu em $LoadSeconds s."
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

try {
  New-Item -ItemType Directory -Force -Path (Join-Path $data "computers") | Out-Null
  Set-Content -LiteralPath (Join-Path $data "computers\computers.json") -Value "{}" -Encoding utf8NoBOM
  $settings = Join-Path $data "settings.json"
  if (-not (Test-Path -LiteralPath $settings)) { Set-Content -LiteralPath $settings -Value '{"aceitaAvisos":false}' -Encoding utf8NoBOM }
  Set-Content -LiteralPath $told -Value "0"
  $env:KB_FAKE_GUESTS = $told
  $env:BRIDGE_LANGUAGE = "pt"
  if (Test-Held) { throw "antes de abrir a Bridge, o Windows já diz que ela o segura." }

  Start-Step "sem agente de fora, o Windows pode dormir"
  $bridge = Start-Process -FilePath (Join-Path $work "bridge.exe") -ArgumentList @("--section", "bridge") -PassThru
  $null = $bridge.Handle
  Wait-Until "a janela abrir" { Test-Says "Agentes" }
  Clear-OtherWindows $bridge.Id
  Start-Sleep -Seconds 5
  if (Test-Held) { throw "sem agente de fora, a Bridge segura o Windows." }
  if (Test-Says $lid) { throw "sem agente de fora, a janela diz que o Windows não dorme." }

  Start-Step "com um agente de fora, o Windows não dorme, e a janela diz"
  Set-Content -LiteralPath $told -Value "1"
  Wait-Until "a Bridge segurar o Windows" { Test-Held }
  Wait-Until "a janela dizer que o Windows não dorme" { Test-Says $lid }
  Save-Window "awake-1-held"

  Start-Step "com a janela fechada, na bandeja, continua a segurar"
  if (-not $bridge.CloseMainWindow()) { throw "a Bridge não recebeu o pedido de fechar a janela." }
  Wait-Until "a janela esconder-se" { -not (Test-Says "Agentes") }
  Start-Sleep -Seconds 25
  if (-not (Test-Held)) { throw "na bandeja, a Bridge deixou de segurar o Windows." }

  Start-Step "na bandeja, o agente sai e outro chega"
  Set-Content -LiteralPath $told -Value "0"
  Wait-Until "a Bridge largar o Windows" { -not (Test-Held) }
  Set-Content -LiteralPath $told -Value "2"
  Wait-Until "a Bridge voltar a segurar o Windows" { Test-Held }

  Start-Step "fechada de vez, não segura nada"
  Stop-Process -Id $bridge.Id -Force
  Wait-Until "a Bridge fechada largar o Windows" { -not (Test-Held) }
  Write-Host "awake-windows: só com um agente de fora é que a Bridge segura o Windows, também na bandeja, e larga-o quando ele sai ou quando ela fecha."
}
catch {
  $why = $_
  try { Save-Window "awake-failed" } catch { Write-Host "sem imagem da falha: $($_.Exception.Message)" }
  & powercfg /requests | Write-Host
  if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Encoding UTF8 -Tail 40 | Write-Host }
  throw "em '$step', $why"
}
finally {
  Get-Process -Name bridge, bridge-host -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}
