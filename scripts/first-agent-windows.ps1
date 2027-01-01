param([Parameter(Mandatory)][string]$Claude, [Parameter(Mandatory)][string]$Shots, [int]$LoadSeconds = 60)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "instala a Bridge e põe um claude imitado na pasta da pessoa: só corre no CI." }
. (Join-Path $PSScriptRoot "windows-clear.ps1")
. (Join-Path $PSScriptRoot "window-hands.ps1")
$root = Split-Path $PSScriptRoot -Parent
$place = Join-Path $env:LOCALAPPDATA "Bridge"
$data = Join-Path $env:APPDATA "KiwiBridge"
$program = Join-Path $env:USERPROFILE ".local\bin\claude.exe"
$work = Join-Path $env:RUNNER_TEMP "bridge-first-agent-$PID"
$log = Join-Path $place "Logs\bridge.log"
$app = $null

foreach ($used in $place, $data, $program) {
  if (Test-Path -LiteralPath $used) { throw "esta máquina não está limpa: já há $used" }
}
$installers = @(Get-ChildItem -LiteralPath (Join-Path $root "tauri\target\installer") -Filter "*-setup.exe" -File -Recurse)
if ($installers.Count -ne 1) { throw "devia haver um instalador, e há $($installers.Count)." }
New-Item -ItemType Directory -Force -Path $Shots, $work, (Split-Path $program -Parent) | Out-Null
$Shots = (Resolve-Path -LiteralPath $Shots).Path

function Get-Agents {
  $said = (& $program agents --json --all) -join "`n"
  if ($LASTEXITCODE -ne 0) { throw "o claude imitado saiu com $LASTEXITCODE." }
  return @($said | ConvertFrom-Json)
}

try {
  Copy-Item -LiteralPath $Claude -Destination $program
  $env:KB_FAKE_CLAUDE_HOME = $work
  $env:BRIDGE_LANGUAGE = "pt"
  $setup = Start-Process -FilePath $installers[0].FullName -ArgumentList "/S" -PassThru -Wait
  if ($setup.ExitCode -ne 0) { throw "o instalador saiu com $($setup.ExitCode)." }
  if (@(Get-Agents).Count -ne 0) { throw "numa máquina limpa não devia haver agentes." }

  $app = Start-Process -FilePath (Join-Path $place "bridge.exe") -PassThru
  $null = $app.Handle
  Push-Button "Sim, pode aceitar sozinha"
  Wait-Until "a pergunta sair" { -not (@(Get-Words) -ccontains "Sim, pode aceitar sozinha") }
  Push-Button "Agente"
  Wait-Until "a folha do novo agente" { @(Get-Words) -ccontains "Novo agente no Windows" }
  Clear-OtherWindows $app.Id
  (Save-Window "first-agent-1-sheet").Dispose()
  Push-Button "Abrir"
  Wait-Until "o primeiro agente" { @(Get-Agents).Count -eq 1 }
  $name = @(Get-Agents)[0].name
  if (-not $name) { throw "o agente ficou sem nome." }
  Wait-Until "a folha fechar" { -not (@(Get-Words) -ccontains "Novo agente no Windows") }
  Wait-Until "o agente '$name' na lista" { @(Get-Words) -ccontains $name }
  Clear-OtherWindows $app.Id
  (Save-Window "first-agent-2-open").Dispose()
  Write-Host "first-agent-windows: numa máquina limpa, do instalador ao primeiro agente, só com cliques na janela."
}
catch {
  $why = $_
  try { (Save-Window "first-agent-failed").Dispose() } catch { Write-Host "sem imagem da falha: $($_.Exception.Message)" }
  if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Encoding UTF8 -Tail 40 | Write-Host }
  throw $why
}
finally {
  Get-Process -Name bridge, bridge-host, claude -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  Start-Sleep -Seconds 1
  $uninstaller = Join-Path $place "uninstall.exe"
  if (Test-Path -LiteralPath $uninstaller) { Start-Process -FilePath $uninstaller -ArgumentList "/S", "_?=$place" -Wait }
  foreach ($folder in $work, $place, $data, $program) { Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue }
}
