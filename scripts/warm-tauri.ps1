param([int]$LoadSeconds = 50)
$ErrorActionPreference = "Stop"
$exe = Join-Path (Split-Path $PSScriptRoot -Parent) "tauri\target\release\bridge.exe"
if (-not (Test-Path -LiteralPath $exe)) {
  throw "não achei $exe. Monte antes: cd tauri; bun run tauri build --bundles nsis --config src-tauri/installer.conf.json (depois do scripts/stage-host.sh)"
}
$clock = [System.Diagnostics.Stopwatch]::StartNew()
$app = Start-Process -FilePath $exe -ArgumentList "--demo", "--demo-glass", "nenhum" -PassThru
$folder = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($app.Id)"
$log = Join-Path $folder "Logs\bridge.log"
try {
  $loaded = $false
  while (-not $loaded -and $clock.Elapsed.TotalSeconds -lt $LoadSeconds) {
    Start-Sleep -Milliseconds 500
    if ($app.HasExited) { throw "a primeira abertura da máquina fechou sozinha (saída $($app.ExitCode))." }
    $loaded = (Test-Path -LiteralPath $log) -and (Select-String -LiteralPath $log -SimpleMatch "A página carregou" -Quiet)
  }
  if (-not $loaded) { throw "a primeira abertura da máquina não carregou a página em $LoadSeconds s." }
  Write-Output "a primeira abertura da máquina carregou a página em $([int]$clock.Elapsed.TotalSeconds) s e não conta em medida nenhuma."
  Start-Sleep -Seconds 15
}
finally {
  if (-not $app.HasExited) { & taskkill /PID $app.Id /T /F | Out-Null }
  $app.WaitForExit(10000) | Out-Null
  if (Test-Path -LiteralPath $folder) { Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue }
}
