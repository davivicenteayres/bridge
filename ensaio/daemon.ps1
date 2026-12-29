$ErrorActionPreference = "Stop"
$kiwi = (Resolve-Path "kiwi\kiwi-windows-x64.exe").Path
$root = Join-Path $env:RUNNER_TEMP "ensaio"
$env:KIWI_HOME = Join-Path $root "home"
$env:RELAY_DATA = Join-Path $root "relay"
$env:SEAT_FOLDER = Join-Path $root "projeto"
$env:READY = Join-Path $root "pronto.txt"
New-Item -ItemType Directory -Path $env:KIWI_HOME, $env:RELAY_DATA, $env:SEAT_FOLDER | Out-Null
$gitBin = "C:\Program Files\Git\usr\bin"
$failed = 0
function Test-Case([bool]$ok, [string]$what) {
  if ($ok) { Write-Host "  ok     $what" } else { Write-Host "  FALHOU $what"; $script:failed++ }
}
$clean = ($env:Path -split ";" | Where-Object { $_ -and -not (Test-Path -LiteralPath (Join-Path $_ "ps.exe")) -and -not (Test-Path -LiteralPath (Join-Path $_ "claude.exe")) }) -join ";"
$fake = Join-Path $root "claude-falso"
New-Item -ItemType Directory -Path $fake | Out-Null
Set-Content -LiteralPath (Join-Path $root "claude.ts") -Value 'console.log("[]")'
& bun build --compile (Join-Path $root "claude.ts") --outfile (Join-Path $fake "claude.exe") | Out-Null
$withGit = "$gitBin;$fake;$clean"
$standIn = Start-Process powershell -ArgumentList "-NoProfile", "-Command", "Start-Sleep 1200" -PassThru -WindowStyle Hidden
$env:STAND_IN = $standIn.Id
Write-Host "--- o ps do Git, com o pid de um processo do Windows"
$ErrorActionPreference = "Continue"
$said = & "$gitBin\ps.exe" -o lstart= -p $standIn.Id 2>&1 | Out-String
$psCode = $LASTEXITCODE
$ErrorActionPreference = "Stop"
Test-Case ($psCode -ne 0 -and $said -like "*unknown option*") "o ps do Git recusa o -o (saída $psCode)"
Copy-Item ensaio\prep.ts channels\prep-ensaio.ts
$relay = Start-Process cmd.exe -ArgumentList "/c", "bun prep-ensaio.ts" -WorkingDirectory channels -PassThru -WindowStyle Hidden -RedirectStandardError (Join-Path $root "relay.err")
for ($i = 0; $i -lt 60 -and -not (Test-Path $env:READY); $i++) { Start-Sleep 1 }
if (-not (Test-Path $env:READY)) { Get-Content (Join-Path $root "relay.err"); throw "o relay local não subiu." }

function Get-Daemon { return @(Get-CimInstance Win32_Process | Where-Object { $_.Name -like "kiwi*" -and $_.CommandLine -match "\sdaemon\s*$" }) }
function Invoke-Kiwi([string]$path, [string[]]$more) {
  $env:Path = $path
  Push-Location $env:SEAT_FOLDER
  try {
    $ErrorActionPreference = "Continue"
    return (& $kiwi @more 2>&1 | Out-String)
  } finally { Pop-Location; $env:Path = $script:withGit }
}
function Measure-Ps([int]$daemon, [int]$seconds) {
  Get-Event -SourceIdentifier nasceu -ErrorAction SilentlyContinue | Remove-Event
  Start-Sleep $seconds
  $born = @(Get-Event -SourceIdentifier nasceu -ErrorAction SilentlyContinue | ForEach-Object { $_.SourceEventArgs.NewEvent })
  $mine = @($born | Where-Object { $_.ParentProcessID -eq $daemon })
  Write-Host "    filhos do daemon em $seconds s: $(($mine | Group-Object ProcessName | ForEach-Object { "$($_.Name) x$($_.Count)" }) -join ', ')"
  return [pscustomobject]@{ Ps = @($mine | Where-Object { $_.ProcessName -eq "ps.exe" }).Count; Any = $mine.Count }
}
function Get-Seat {
  $all = (Invoke-Kiwi $script:clean @("seat", "list", "--all", "--json")) | ConvertFrom-Json
  return ($all.seats | Where-Object { $_.handle -eq "claude" } | Select-Object channel, handle, session, running, pid, state, stale | ConvertTo-Json -Compress)
}
Register-CimIndicationEvent -ClassName Win32_ProcessStartTrace -SourceIdentifier nasceu

Write-Host "--- 1. daemon ligado com o usr\bin do Git no PATH (como hoje)"
Invoke-Kiwi $withGit @("-c", "test", "--as", "claude", "status") | Write-Host
Start-Sleep 5
$one = @(Get-Daemon)
Write-Host "    daemons: $($one.ProcessId -join ', ')"
Test-Case ($one.Count -eq 1) "um daemon de pé"
$bad = Measure-Ps $one[0].ProcessId 90
Test-Case ($bad.Ps -ge 15) "o defeito aparece: $($bad.Ps) ps.exe em 90 s"
$seatBad = Get-Seat
Write-Host "    assento: $seatBad"

Write-Host "--- 2. daemon ligado sem ps no PATH (o contorno)"
Stop-Process -Id $one[0].ProcessId -Force
Start-Sleep 3
New-Item -ItemType Directory -Force -Path "$env:USERPROFILE\.kiwi\bin" | Out-Null
Copy-Item -LiteralPath $kiwi -Destination "$env:USERPROFILE\.kiwi\bin\kiwi.exe"
& powershell -NoProfile -File ensaio\linha.ps1 | Write-Host
Start-Sleep 5
$two = @(Get-Daemon)
Write-Host "    daemons: $($two.ProcessId -join ', ')"
Test-Case ($two.Count -eq 1 -and $two[0].ProcessId -ne $one[0].ProcessId) "um daemon novo de pé"
$good = Measure-Ps $two[0].ProcessId 90
Test-Case ($good.Any -eq 0) "nenhum processo aberto pelo daemon em 90 s"
$seatGood = Get-Seat
Write-Host "    assento: $seatGood"
Test-Case ($seatGood -eq $seatBad) "o assento é lido igual com e sem o ps"
Test-Case ($seatGood -like '*"running":true*') "o assento aparece rodando"

Write-Host "--- 3. depois, o agente usa o kiwi com o Git no PATH"
Invoke-Kiwi $withGit @("-c", "test", "--as", "claude", "status") | Out-Null
Invoke-Kiwi $withGit @("-c", "test", "--as", "claude", "send", "teste") | Write-Host
Start-Sleep 3
$three = @(Get-Daemon)
Write-Host "    daemons: $($three.ProcessId -join ', ')"
Test-Case ($three.Count -eq 1 -and $three[0].ProcessId -eq $two[0].ProcessId) "o mesmo daemon continua, sem outro no lugar"
$after = Measure-Ps $three[0].ProcessId 90
Test-Case ($after.Any -eq 0) "e continua sem abrir processo"

Unregister-Event -SourceIdentifier nasceu
Get-Daemon | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
Stop-Process -Id $relay.Id, $standIn.Id -Force -ErrorAction SilentlyContinue
if ($failed -gt 0) { throw "ensaio: $failed caso(s) falharam." }
Write-Host "ensaio: tudo certo."
exit 0
