param([Parameter(Mandatory)][string]$Claude, [Parameter(Mandatory)][string]$Asks, [Parameter(Mandatory)][string]$Shots, [int]$LoadSeconds = 60)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "abre o Claude Code verdadeiro na pasta da pessoa: só corre no CI." }
. (Join-Path $PSScriptRoot "windows-clear.ps1")
. (Join-Path $PSScriptRoot "window-hands.ps1")
$root = Split-Path $PSScriptRoot -Parent
$place = Join-Path $env:LOCALAPPDATA "Bridge"
$data = Join-Path $env:APPDATA "KiwiBridge"
$program = Join-Path $env:USERPROFILE ".local\bin\claude.exe"
$work = Join-Path $env:RUNNER_TEMP "bridge-list-$PID"
$log = Join-Path $place "Logs\bridge.log"
$app = $null
$team = $null
foreach ($used in $place, $data, $program, (Join-Path $env:USERPROFILE ".claude")) {
  if (Test-Path -LiteralPath $used) { throw "esta máquina não está limpa: já há $used" }
}
$installers = @(Get-ChildItem -LiteralPath (Join-Path $root "tauri\target\installer") -Filter "*-setup.exe" -File -Recurse)
if ($installers.Count -ne 1) { throw "devia haver um instalador, e há $($installers.Count)." }
New-Item -ItemType Directory -Force -Path $Shots, $work, $data, (Split-Path $program -Parent) | Out-Null
$Shots = (Resolve-Path -LiteralPath $Shots).Path
$words = @("pronto", "trabalhando", "esperando", "precisa de você", "dormindo", "parado", "falhou", "sem estado")

function Get-Real {
  $said = (& $program agents --json --all) -join "`n"
  if ($LASTEXITCODE -ne 0) { throw "o Claude Code saiu com $LASTEXITCODE." }
  $lines = foreach ($agent in @($said | ConvertFrom-Json)) {
    $word = switch ($agent.state) {
      "working" { if ($agent.status -ceq "idle") { "esperando" } else { "trabalhando" } }
      "blocked" { "precisa de você" }
      "done" { "esperando" }
      "stopped" { "parado" }
      "failed" { "falhou" }
      default { "sem estado" }
    }
    if (-not $agent.pid -and $agent.state -in "working", "blocked", "done") { $word = "dormindo" }
    "$($agent.name): $word"
  }
  return @($lines | Sort-Object) -join "`n"
}

function Get-Shown {
  $names = @((& $program agents --json --all) -join "`n" | ConvertFrom-Json | ForEach-Object { $_.name })
  $lines = foreach ($said in @(Get-Words)) {
    foreach ($name in $names) {
      foreach ($word in $words) {
        if ("$said" -cmatch "^$([regex]::Escape($name))–dentro$([regex]::Escape($word))(\d|–|agora|$)") { "${name}: $word" }
      }
    }
  }
  return @($lines | Sort-Object) -join "`n"
}

function Assert-Same-List([string]$when) {
  Wait-Until "$when, a janela mostrar a lista do Claude Code" { $script:real = Get-Real; $script:shown = Get-Shown; $script:real -ceq $script:shown }
  Write-Host "$when, a mesma lista nos dois:`n$script:shown"
}

try {
  Copy-Item -LiteralPath $Claude -Destination $program
  Copy-Item -LiteralPath (Join-Path $root "Tests\shared\kept\core\settings\1.json") -Destination (Join-Path $data "settings.json")
  $env:BRIDGE_LANGUAGE = "pt"
  $team = Start-Process -FilePath (Resolve-Path -LiteralPath $Asks).Path -ArgumentList "--claude", "`"$program`"", "--team", "`"$work`"" -PassThru -NoNewWindow
  $null = $team.Handle
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  while (-not (Test-Path -LiteralPath (Join-Path $work "ready"))) {
    if ($team.HasExited -or $clock.Elapsed.TotalSeconds -gt 200) { throw "o Claude Code verdadeiro não pôs um agente em cada estado." }
    Start-Sleep -Milliseconds 500
  }
  $setup = Start-Process -FilePath $installers[0].FullName -ArgumentList "/S" -PassThru
  $null = $setup.Handle
  if (-not $setup.WaitForExit(120000) -or $setup.ExitCode -ne 0) { throw "o instalador não acabou bem." }
  $app = Start-Process -FilePath (Join-Path $place "bridge.exe") -PassThru
  $null = $app.Handle
  Assert-Same-List "com um agente em cada estado"
  foreach ($state in "trabalha: trabalhando", "espera: esperando", "precisa: precisa de você", "parado: parado", "volta: esperando") {
    if (($script:shown -split "`n") -cnotcontains $state) { throw "faltou o estado '$state': a prova não os via todos." }
  }
  Clear-OtherWindows $app.Id
  (Save-Window "real-list").Dispose()
  $waiting = @((& $program agents --json --all) -join "`n" | ConvertFrom-Json | Where-Object { $_.name -ceq "espera" })[0].id
  & $program stop $waiting | Out-Null
  Assert-Same-List "parado um agente no terminal"
  if (($script:shown -split "`n") -cnotcontains "espera: parado") { throw "a janela não mostrou que o agente parou." }
  & $program rm $waiting | Out-Null
  Assert-Same-List "tirado esse agente da lista"
  if ($script:shown.Contains("espera:")) { throw "a janela ainda mostra o agente que saiu." }
  (Save-Window "real-list-after").Dispose()
  Write-Host "real-list-windows: com o Claude Code verdadeiro e o servidor dele imitado, a janela mostra os mesmos agentes e estados que ele diz, um por cada estado, e quem acabou o turno aparece como esperando mesmo quando ele ainda o chama de working. A janela acompanha quando um para e quando um sai."
}
catch {
  $why = $_
  try { (Save-Window "real-list-failed").Dispose() } catch { Write-Host "sem imagem da falha: $($_.Exception.Message)" }
  foreach ($file in Get-ChildItem (Join-Path $env:USERPROFILE ".claude\jobs") -Recurse -Filter state.json) {
    $j = Get-Content -LiteralPath $file.FullName -Raw | ConvertFrom-Json
    Write-Host "ESTADO $($file.Directory.Name) $($j | Select-Object state, tempo, inFlight, children, needs, detail | ConvertTo-Json -Compress -Depth 5) chaves: $($j.PSObject.Properties.Name -join ',')"
  }
  Write-Host "Claude Code:`n$script:real`nJanela:`n$script:shown"
  if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Encoding UTF8 -Tail 40 | Write-Host }
  throw $why
}
finally {
  New-Item -ItemType File -Force -Path (Join-Path $work "end") | Out-Null
  Get-Process -Name bridge, bridge-host, claude, kb-asks -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}
