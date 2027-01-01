param(
  [string]$Now = "",
  [string]$Before = ""
)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "update-windows: instala e desinstala a Bridge de verdade, só corre no CI." }
$root = Split-Path $PSScriptRoot -Parent
$data = Join-Path $env:APPDATA "KiwiBridge"
$place = Join-Path $env:LOCALAPPDATA "Bridge"
$work = Join-Path $env:RUNNER_TEMP "bridge-update-$PID"
$programs = "bridge.exe", "bridge-host.exe"
$person = "kb-person"
$bytes = [byte[]]::new(24)
[System.Security.Cryptography.RandomNumberGenerator]::Fill($bytes)
$secret = ConvertTo-SecureString ("aA1!" + [Convert]::ToBase64String($bytes)) -AsPlainText -Force

function Find-Installer([string]$Folder) {
  $found = @(Get-ChildItem -LiteralPath $Folder -Filter "*-setup.exe" -File -Recurse)
  if ($found.Count -ne 1) { throw "update-windows: esperava um instalador em $Folder e achei $($found.Count)." }
  return $found[0].FullName
}

function Get-Inside([string]$Installer, [string]$Name) {
  $to = Join-Path $work $Name
  & 7z x $Installer "-o$to" -y | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "update-windows: o 7z não abriu $Installer." }
  return Get-Programs $to
}

function Get-Programs([string]$Folder) {
  return ($programs | ForEach-Object { "$_ " + (Get-FileHash -LiteralPath (Join-Path $Folder $_)).Hash }) -join "`n"
}

function Get-Data {
  $all = Get-ChildItem -LiteralPath $data -Recurse -File -Force | Sort-Object FullName
  return ($all | ForEach-Object { $_.FullName.Substring($data.Length) + " " + (Get-FileHash -LiteralPath $_.FullName).Hash }) -join "`n"
}

function Assert-Same([string]$What, [string]$Want, [string]$Got) {
  if ($Want -ceq $Got) { Write-Output "  ok  $What"; return }
  throw "update-windows: $What.`nDevia ser:`n$Want`nE é:`n$Got"
}

function Open-Bridge {
  $app = Start-Process -FilePath (Join-Path $place "bridge.exe") -PassThru
  Start-Sleep -Seconds 8
  if ($app.HasExited) { throw "update-windows: a Bridge instalada abriu e fechou com $($app.ExitCode)." }
  return $app
}

function Open-HostThatWaits {
  $start = New-Object System.Diagnostics.ProcessStartInfo (Join-Path $place "bridge-host.exe"), "--join"
  & icacls $place /grant "${person}:(OI)(CI)RX" /T /Q | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "update-windows: o icacls saiu com $LASTEXITCODE." }
  $start.UseShellExecute = $false
  $start.UserName = $person
  $start.Domain = $env:COMPUTERNAME
  $start.Password = $secret
  $start.LoadUserProfile = $true
  $start.WorkingDirectory = $env:SystemRoot
  $start.RedirectStandardInput = $true
  $waits = [System.Diagnostics.Process]::Start($start)
  Start-Sleep -Seconds 3
  if ($waits.HasExited) { throw "update-windows: o bridge-host não ficou aberto, saiu com $($waits.ExitCode)." }
  return $waits
}

function Install-Over([string]$Installer, [string]$Inside, [string]$What, [int]$HostTakes) {
  Write-Output $What
  foreach ($name in $programs) { Add-Content -LiteralPath (Join-Path $place $name) -Value "old" -NoNewline }
  $app = Open-Bridge
  $waits = Open-HostThatWaits
  if ($HostTakes -eq 0) {
    Stop-Process -Id $app.Id -Force
    $waits.StandardInput.Close()
    if (-not $waits.WaitForExit(20000)) { throw "update-windows: o bridge-host não fechou com a Bridge." }
  }
  $kept = Get-Data
  $setup = Start-Process -FilePath $Installer -ArgumentList "/S" -PassThru
  $null = $setup.Handle
  $until = (Get-Date).AddSeconds(120)
  $closedAt = $null
  while (-not $setup.HasExited) {
    if ((Get-Date) -gt $until) { throw "update-windows: o instalador não acabou em 120 s." }
    if ($null -eq $closedAt -and $app.HasExited) { $closedAt = Get-Date }
    if ($null -ne $closedAt -and (Get-Date) -gt $closedAt.AddSeconds($HostTakes)) { $waits.StandardInput.Close() }
    Start-Sleep -Milliseconds 200
  }
  $waits.StandardInput.Close()
  if (-not $waits.WaitForExit(20000)) { throw "update-windows: o bridge-host não fechou." }
  Assert-Same "o instalador acabou bem" "0" "$($setup.ExitCode)"
  Assert-Same "fechou a Bridge que estava aberta" "True" "$($app.HasExited)"
  Assert-Same "os dois programas são os deste instalador" $Inside (Get-Programs $place)
  Assert-Same "os dados da pessoa ficaram iguais" $kept (Get-Data)
}

if (-not $Now) { $Now = Find-Installer (Join-Path $root "tauri\target\installer") }
$isSame = -not $Before
$Before = if ($isSame) { $Now } else { Find-Installer $Before }
if (Test-Path -LiteralPath $data) { throw "update-windows: já há dados da Bridge em $data." }
if (Test-Path -LiteralPath $place) { throw "update-windows: já há uma Bridge em $place." }

New-LocalUser -Name $person -Password $secret -AccountNeverExpires | Out-Null
try {
  Add-LocalGroupMember -SID "S-1-5-32-545" -Member $person -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force -Path $work, $data, (Join-Path $data "conversas-guardadas") | Out-Null
  $insideNow = Get-Inside $Now "now"
  $insideBefore = if ($isSame) { $insideNow } else { Get-Inside $Before "before" }
  if (-not $isSame -and $insideNow -ceq $insideBefore) { throw "update-windows: os dois instaladores têm os mesmos programas." }
  Write-Output "os programas do instalador de antes:`n$insideBefore"
  $samples = Join-Path $root "Tests\shared\kept\4f2ea1d4\core"
  foreach ($one in @(("presets", "presets.json"), ("settings", "settings.json"), ("history", "game-history.json"))) {
    $sample = @(Get-ChildItem -LiteralPath (Join-Path $samples $one[0]) -Filter "*.json")[0]
    Copy-Item -LiteralPath $sample.FullName -Destination (Join-Path $data $one[1])
  }
  Set-Content -LiteralPath (Join-Path $data "conversas-guardadas\docs-1.txt") -Value "da pessoa"

  Write-Output "instalar a versão de antes num computador com dados"
  $kept = Get-Data
  $setup = Start-Process -FilePath $Before -ArgumentList "/S" -PassThru -Wait
  Assert-Same "o instalador acabou bem" "0" "$($setup.ExitCode)"
  Assert-Same "os dois programas são os deste instalador" $insideBefore (Get-Programs $place)
  Assert-Same "os dados da pessoa ficaram iguais" $kept (Get-Data)

  Install-Over $Now $insideNow "atualizar com a Bridge aberta, e o bridge-host a demorar 5 s a fechar" 5
  Install-Over $Before $insideBefore "voltar à versão de antes, com a Bridge fechada primeiro" 0
  Install-Over $Now $insideNow "atualizar outra vez, com um bridge-host que não fecha sozinho" 90

  Write-Output "com o programa do túnel preso, a instalação para e não troca nada"
  $stuck = Join-Path $place "bridge-host.exe"
  Add-Content -LiteralPath (Join-Path $place "bridge.exe") -Value "old" -NoNewline
  $kept = Get-Programs $place
  & icacls $stuck /deny "${env:USERNAME}:(W)" /Q | Out-Null
  $setup = Start-Process -FilePath $Now -ArgumentList "/S" -PassThru -Wait
  & icacls $stuck /remove:d $env:USERNAME /Q | Out-Null
  Assert-Same "o instalador diz que não conseguiu" "True" "$($setup.ExitCode -ne 0)"
  Assert-Same "os dois programas continuam os que estavam" $kept (Get-Programs $place)
  $setup = Start-Process -FilePath $Now -ArgumentList "/S" -PassThru -Wait
  Assert-Same "solto, instala" "0" "$($setup.ExitCode)"
  Assert-Same "os dois programas são os deste instalador" $insideNow (Get-Programs $place)

  Write-Output "com o programa do túnel preso, desinstalar avisa e segue"
  $kept = Get-Data
  & icacls $stuck /deny "${env:USERNAME}:(W)" /Q | Out-Null
  $setup = Start-Process -FilePath (Join-Path $place "uninstall.exe") -ArgumentList "/S", "_?=$place" -PassThru -Wait
  Assert-Same "o desinstalador acabou bem" "0" "$($setup.ExitCode)"
  Assert-Same "o app saiu" "False" "$(Test-Path -LiteralPath (Join-Path $place "bridge.exe"))"
  Assert-Same "os dados da pessoa ficaram iguais" $kept (Get-Data)
  Write-Output "  o programa do túnel ficou na pasta: $(Test-Path -LiteralPath $stuck)"
  if (Test-Path -LiteralPath $stuck) { & icacls $stuck /remove:d $env:USERNAME /Q | Out-Null }
  $setup = Start-Process -FilePath $Now -ArgumentList "/S" -PassThru -Wait
  Assert-Same "volta a instalar" $insideNow (Get-Programs $place)

  Write-Output "desinstalar e voltar a instalar"
  $kept = Get-Data
  Start-Process -FilePath (Join-Path $place "uninstall.exe") -ArgumentList "/S", "_?=$place" -Wait
  Assert-Same "os programas saíram" "" (($programs | Where-Object { Test-Path -LiteralPath (Join-Path $place $_) }) -join " ")
  Assert-Same "desinstalar não toca nos dados da pessoa" $kept (Get-Data)
  $setup = Start-Process -FilePath $Now -ArgumentList "/S" -PassThru -Wait
  Assert-Same "o instalador acabou bem" "0" "$($setup.ExitCode)"
  Assert-Same "os dados da pessoa ficaram iguais" $kept (Get-Data)
  $app = Open-Bridge
  Assert-Same "abre com os dados que ficaram" "False" "$($app.HasExited)"
}
finally {
  foreach ($process in @(Get-Process -Name "bridge", "bridge-host" -ErrorAction SilentlyContinue)) {
    if ("$($process.Path)".StartsWith($place, [System.StringComparison]::OrdinalIgnoreCase)) { Stop-Process -Id $process.Id -Force }
  }
  Start-Sleep -Seconds 1
  Remove-LocalUser -Name $person -ErrorAction SilentlyContinue
  foreach ($folder in $work, $place, $data) { Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue }
}
Write-Output "update-windows: atualizar, voltar atrás e reinstalar não perdem nada."
