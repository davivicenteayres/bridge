param([Parameter(Mandatory)][string]$Claude, [Parameter(Mandatory)][string]$Shots, [string]$Before = "", [int]$LoadSeconds = 60)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "instala a Bridge e põe um claude imitado na pasta da pessoa: só corre no CI." }
. (Join-Path $PSScriptRoot "windows-clear.ps1")
. (Join-Path $PSScriptRoot "window-hands.ps1")
$root = Split-Path $PSScriptRoot -Parent
$place = Join-Path $env:LOCALAPPDATA "Bridge"
$data = Join-Path $env:APPDATA "KiwiBridge"
$program = Join-Path $env:USERPROFILE ".local\bin\claude.exe"
$work = Join-Path $env:RUNNER_TEMP "bridge-alive-$PID"
$log = Join-Path $place "Logs\bridge.log"
$app = $null

foreach ($used in $place, $data, $program) {
  if (Test-Path -LiteralPath $used) { throw "esta máquina não está limpa: já há $used" }
}
function Find-Installer([string]$Folder) {
  $found = @(Get-ChildItem -LiteralPath $Folder -Filter "*-setup.exe" -File -Recurse)
  if ($found.Count -ne 1) { throw "devia haver um instalador em $Folder, e há $($found.Count)." }
  return $found[0].FullName
}
$now = Find-Installer (Join-Path $root "tauri\target\installer")
$old = if ($Before) { Find-Installer $Before } else { $now }
New-Item -ItemType Directory -Force -Path $Shots, $work, $data, (Join-Path $data "computers"), (Split-Path $program -Parent) | Out-Null
$Shots = (Resolve-Path -LiteralPath $Shots).Path

function Get-Agents {
  $said = (& $program agents --json --all) -join "`n"
  if ($LASTEXITCODE -ne 0) { throw "o claude imitado saiu com $LASTEXITCODE." }
  return @($said | ConvertFrom-Json)
}

function Get-Lives {
  $lines = foreach ($agent in @(Get-Agents | Sort-Object id)) {
    $lives = Get-Process -Id $agent.pid -ErrorAction SilentlyContinue
    $since = if ($null -eq $lives) { "morto" } else { $lives.StartTime.ToUniversalTime().ToString("o") }
    "$($agent.name) $($agent.sessionId) $($agent.state) $($agent.pid) $since"
  }
  return $lines -join "`n"
}

function Get-Talks {
  $talks = Get-ChildItem -LiteralPath (Join-Path $work ".claude\projects") -Recurse -File | Sort-Object FullName
  return ($talks | ForEach-Object { "$($_.Name) $((Get-FileHash -LiteralPath $_.FullName).Hash)" }) -join "`n"
}

function Get-Kept {
  return ($kept.Keys | Sort-Object | ForEach-Object { "$_ $((Get-FileHash -LiteralPath (Join-Path $data $_)).Hash)" }) -join "`n"
}

function Assert-Same([string]$What, [string]$Want, [string]$Got) {
  if ($Want -cne $Got) { throw "$What.`nDevia ser:`n$Want`nE é:`n$Got" }
  Write-Host "  ok  $What"
}

function Install-Bridge([string]$Installer) {
  $setup = Start-Process -FilePath $Installer -ArgumentList "/S" -PassThru
  $null = $setup.Handle
  if (-not $setup.WaitForExit(120000)) { throw "o instalador não acabou em 120 s." }
  if ($setup.ExitCode -ne 0) { throw "o instalador saiu com $($setup.ExitCode)." }
}

function Open-Bridge {
  $script:app = Start-Process -FilePath (Join-Path $place "bridge.exe") -PassThru
  $null = $script:app.Handle
}

function Test-Says([string]$Words) {
  return @(Get-Words | Where-Object { "$_".Contains($Words) }).Count -gt 0
}

function Find-Field([string]$Name) {
  foreach ($element in @(Get-Elements)) {
    try {
      $value = $null
      if ($element.Current.Name -ceq $Name -and $element.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit -and $element.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$value)) { return $value }
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
  return $null
}

function Set-Field([string]$Name, [string]$Text) {
  Wait-Until "haver o campo '$Name'" { $null -ne (Find-Field $Name) }
  (Find-Field $Name).SetValue($Text)
  Wait-Until "o campo '$Name' ter '$Text'" { $field = Find-Field $Name; $null -ne $field -and $field.Current.Value -ceq $Text }
}

function Open-Agent([int]$Count) {
  Push-Button "Agente"
  Wait-Until "a folha do novo agente" { Test-Says "Novo agente no Windows" }
  Set-Field "Mensagem inicial" "conversa $Count"
  Push-Button "Abrir"
  Wait-Until "$Count agente(s)" { @(Get-Agents).Count -eq $Count }
  Wait-Until "a folha fechar" { -not (Test-Says "Novo agente no Windows") }
}

$kept = @{
  "presets.json"                = "Tests\shared\kept\core\presets\1.json"
  "settings.json"               = "Tests\shared\kept\core\settings\1.json"
  "game-history.json"           = "Tests\shared\kept\core\history\1.json"
  "computers\computers.json"    = "Tests\shared\kept\host\computers\1.json"
}

try {
  Copy-Item -LiteralPath $Claude -Destination $program
  foreach ($name in $kept.Keys) { Copy-Item -LiteralPath (Join-Path $root $kept[$name]) -Destination (Join-Path $data $name) }
  $env:KB_FAKE_CLAUDE_HOME = $work
  $env:KB_FAKE_CLAUDE_LIVES = "1"
  $env:BRIDGE_LANGUAGE = "pt"

  Write-Host "a versão de antes, com dois agentes abertos pela janela"
  Install-Bridge $old
  Open-Bridge
  Open-Agent 1
  Open-Agent 2
  $names = @(Get-Agents | ForEach-Object { $_.name })
  foreach ($name in $names) { Wait-Until "'$name' na lista" { Test-Says $name } }
  Clear-OtherWindows $app.Id
  (Save-Window "alive-1-before").Dispose()
  $lives = Get-Lives
  if ($lives.Contains("morto")) { throw "os agentes imitados já não viviam antes de atualizar:`n$lives" }
  Write-Host $lives
  $talks = Get-Talks
  if (@($talks -split "`n").Count -ne 2) { throw "deviam estar guardadas duas conversas, e estão:`n$talks" }
  $files = Get-Kept
  $programs = (Get-FileHash -LiteralPath (Join-Path $place "bridge.exe")).Hash

  Write-Host "a versão nova por cima, com a Bridge aberta"
  Install-Bridge $now
  Assert-Same "a Bridge de antes fechou" "True" "$($app.HasExited)"
  if ($Before) { Assert-Same "o programa é outro" "True" "$($programs -cne (Get-FileHash -LiteralPath (Join-Path $place 'bridge.exe')).Hash)" }
  Assert-Same "os agentes são os mesmos processos" $lives (Get-Lives)
  Assert-Same "as conversas estão iguais" $talks (Get-Talks)
  Assert-Same "presets, histórico, ajustes e computadores juntados estão iguais" $files (Get-Kept)

  Write-Host "a versão nova aberta"
  Open-Bridge
  foreach ($name in $names) { Wait-Until "'$name' na lista da nova" { Test-Says $name } }
  Wait-Until "o botão de abrir um agente, sem login pelo meio" { Test-Says "Agente" }
  Clear-OtherWindows $app.Id
  (Save-Window "alive-2-after").Dispose()
  Push-Button "Presets"
  Wait-Until "o preset da pessoa" { Test-Says "Docs" }
  (Save-Window "alive-3-presets").Dispose()
  Push-Button "Histórico"
  Wait-Until "o histórico da pessoa" { Test-Says "docs-1" }
  (Save-Window "alive-4-history").Dispose()
  Assert-Same "com a nova aberta, os agentes são os mesmos processos" $lives (Get-Lives)
  Assert-Same "com a nova aberta, as conversas estão iguais" $talks (Get-Talks)
  Assert-Same "com a nova aberta, os dados estão iguais" $files (Get-Kept)

  Write-Host "a versão nova manda nos agentes da de antes"
  $stays, $goes = $names[0], $names[1]
  Push-Button "Agentes"
  Push-Button "Parar o agente $goes"
  Push-Button "Parar"
  Wait-Until "só '$goes' parar" {
    $all = @(Get-Agents)
    @($all | Where-Object { $_.name -ceq $stays -and $_.pid }).Count -eq 1 -and @($all | Where-Object { $_.name -ceq $goes -and $_.pid }).Count -eq 0
  }
  Write-Host "update-alive-windows: a Bridge atualizada por cima, aberta, não para agentes, não muda conversas, presets, histórico nem computadores juntados, e abre logo a funcionar."
}
catch {
  $why = $_
  try { (Save-Window "alive-failed").Dispose() } catch { Write-Host "sem imagem da falha: $($_.Exception.Message)" }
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
