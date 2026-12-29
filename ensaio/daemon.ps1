$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path "$env:USERPROFILE\.kiwi\bin" | Out-Null
$kiwi = "$env:USERPROFILE\.kiwi\bin\kiwi.exe"
Copy-Item "kiwi\kiwi-windows-x64.exe" $kiwi
$root = Join-Path $env:RUNNER_TEMP "ensaio"
$env:KIWI_HOME = "$env:USERPROFILE\.kiwi"
$env:RELAY_DATA = Join-Path $root "relay"
$env:SEAT_FOLDER = Join-Path $root "projeto"
$env:READY = Join-Path $root "pronto.txt"
New-Item -ItemType Directory -Force -Path $env:KIWI_HOME, $env:RELAY_DATA, $env:SEAT_FOLDER | Out-Null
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

Write-Host "--- 1. como esta hoje: 2026.12.10 com o contorno"
Write-Host "    versao: $(& $kiwi --version)"
& powershell -NoProfile -File ensaio\linha.ps1 | Write-Host
Start-Sleep 8
Invoke-Kiwi $withGit @("-c", "test", "--as", "claude", "status") | Write-Host
$one = @(Get-Daemon)
Test-Case ($one.Count -eq 1) "um daemon antigo de pe ($($one.ProcessId -join ', '))"
$seatOld = Get-Seat
Write-Host "    assento: $seatOld"

Write-Host "--- 2. a colagem, com um agente chamando o kiwi sem parar"
$env:Path = $withGit
$stop = Join-Path $root "pare.txt"
$calls = Join-Path $root "chamadas.txt"
$noisy = "Set-Location '$env:SEAT_FOLDER'; while (-not (Test-Path '$stop')) { try { `$o = & '$kiwi' -c test --as claude status 2>&1 | Out-String; Add-Content '$calls' `"`$LASTEXITCODE `$((`$o -split '\n')[0])`" } catch { Add-Content '$calls' 'sem kiwi' }; Start-Sleep -Milliseconds 200 }"
$agents = @(1..3 | ForEach-Object { Start-Process powershell -ArgumentList "-NoProfile", "-EncodedCommand", ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($noisy))) -PassThru -WindowStyle Hidden })
Start-Sleep 5
$text = [IO.File]::ReadAllText((Resolve-Path ensaio\troca.ps1))
$paste = Join-Path $root "colagem.txt"
[IO.File]::WriteAllText($paste, $text + "`nexit`n", (New-Object Text.UTF8Encoding($false)))
$clock = [Diagnostics.Stopwatch]::StartNew()
$said = cmd /c "powershell -NoProfile -NoLogo -Command - < `"$paste`" 2>&1" | Out-String
Write-Host $said
Write-Host "    levou $([int]$clock.Elapsed.TotalSeconds) s"
Test-Case ($said -like "*kiwi 2026.12.12 | daemon certo: True*") "a colagem diz a versao e o daemon certo"
$two = @(Get-Daemon)
Test-Case ($two.Count -eq 1 -and $two[0].ProcessId -ne $one[0].ProcessId) "um daemon novo so ($($two.ProcessId -join ', '))"
$busy = Measure-Ps $two[0].ProcessId 60
Test-Case ($busy.Any -eq 0) "nada aberto pelo daemon em 60 s, com os agentes chamando"
Set-Content $stop x
$agents | Wait-Process -Timeout 40 -ErrorAction SilentlyContinue
Write-Host "    chamadas: $((Get-Content $calls | Group-Object | Sort-Object Count -Descending | Select-Object -First 6 | ForEach-Object { "$($_.Count)x [$($_.Name)]" }) -join ' ; ')"
$last = @(Get-Content $calls | Where-Object { $_.Trim() } | Select-Object -Last 5)
Test-Case (@($last | Where-Object { $_ -like "0 *" }).Count -eq 5) "as ultimas chamadas dos agentes funcionam"

Write-Host "--- 3. depois da troca"
$seatNew = Get-Seat
Write-Host "    assento: $seatNew"
Test-Case ($seatNew -eq $seatOld) "o assento do agente e o mesmo"
Invoke-Kiwi $withGit @("-c", "test", "--as", "claude", "send", "depois da troca") | Write-Host
Test-Case ($LASTEXITCODE -eq 0) "o agente manda mensagem no canal"
$three = @(Get-Daemon)
Test-Case ($three.Count -eq 1 -and $three[0].ProcessId -eq $two[0].ProcessId) "o mesmo daemon continua"
$after = Measure-Ps $two[0].ProcessId 60
Test-Case ($after.Any -eq 0) "e continua sem abrir processo em 60 s"
$old = @(Get-ChildItem "$env:USERPROFILE\.kiwi\bin\antes-*.exe")
Test-Case ($old.Count -eq 1) "o kiwi antigo ficou guardado"

Unregister-Event -SourceIdentifier nasceu
Get-Daemon | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
Stop-Process -Id $relay.Id, $standIn.Id -Force -ErrorAction SilentlyContinue
if ($failed -gt 0) { throw "ensaio: $failed caso(s) falharam." }
Write-Host "ensaio: tudo certo."
exit 0
