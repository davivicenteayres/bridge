param([int]$LoadSeconds = 30)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root "tauri\target\release\bridge.exe"
$out = Join-Path $root "tauri\target\trace"
if (-not $env:CI) {
  throw "o trace liga a porta de depuração do WebView2, então só roda no CI (SECURITY.md)."
}
if (-not (Test-Path -LiteralPath $exe)) {
  throw "não achei $exe. Monte antes: cd tauri; bun run tauri build --bundles nsis"
}
if (Test-Path -LiteralPath $out) { Remove-Item -LiteralPath $out -Recurse -Force }
New-Item -ItemType Directory -Force -Path $out | Out-Null

$free = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, 0)
$free.Start()
$port = $free.LocalEndpoint.Port
$free.Stop()

$stderr = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-trace-stderr-$PID.txt"
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$port"
try {
  $app = Start-Process -FilePath $exe -ArgumentList @("--demo") -PassThru -RedirectStandardError $stderr
} finally {
  Remove-Item Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
}

function Get-PortWords {
  $browsers = @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" -ErrorAction SilentlyContinue |
      Where-Object { $_.CommandLine -notmatch '--type=' })
  $lines = @("processos do WebView2 sem --type (o navegador): $($browsers.Count).")
  foreach ($browser in $browsers) {
    $asked = if ($browser.CommandLine -match '--remote-debugging-port=(\d+)') { "pediu a porta $($Matches[1])" } else { "sem --remote-debugging-port" }
    $listening = @(Get-NetTCPConnection -State Listen -OwningProcess $browser.ProcessId -ErrorAction SilentlyContinue |
        ForEach-Object { "$($_.LocalAddress):$($_.LocalPort)" })
    $lines += "pid $($browser.ProcessId): $asked; escuta em: $(if ($listening.Count -gt 0) { $listening -join ', ' } else { 'nada' })."
  }
  $active = @(Get-ChildItem -LiteralPath ([System.IO.Path]::GetTempPath()) -Filter "DevToolsActivePort" -Recurse -ErrorAction SilentlyContinue |
      Where-Object { $_.FullName -like "*bridge-demo-$($app.Id)*" })
  $lines += if ($active.Count -gt 0) { "DevToolsActivePort: $((Get-Content -LiteralPath $active[0].FullName -TotalCount 1))." } else { "nenhum DevToolsActivePort na pasta da demonstração." }
  return $lines -join "`n"
}

try {
  Push-Location (Join-Path $root "tauri")
  try {
    & bun trace/run.ts --port $port --out $out --wait $LoadSeconds
    $code = $LASTEXITCODE
  } finally {
    Pop-Location
  }
  $outside = @(Get-NetTCPConnection -State Listen -LocalPort $port -ErrorAction SilentlyContinue |
      Where-Object { $_.LocalAddress -ne "127.0.0.1" -and $_.LocalAddress -ne "::1" })
  if ($outside.Count -gt 0) {
    throw "a porta de depuração $port escutava fora do próprio computador: $($outside.LocalAddress -join ', ')."
  }
  if ($app.HasExited) {
    $said = if (Test-Path -LiteralPath $stderr) { (Get-Content -LiteralPath $stderr -Encoding UTF8 -Tail 40) -join "`n" } else { "" }
    throw "a Bridge fechou sozinha durante o trace (saída $($app.ExitCode)).`n$said"
  }
  if ($code -ne 0) { throw "o trace de fluidez recusou a Bridge (saída $code): o motivo está nas linhas acima.`n$(Get-PortWords)" }
  Write-Output "o trace de fluidez passou, com a porta de depuração só em 127.0.0.1 e só nesta Bridge da demonstração. Os traces e o numeros.json estão em $out."
} finally {
  if (-not $app.HasExited) {
    & taskkill /PID $app.Id /T /F | Out-Null
    if (-not $app.WaitForExit(10000)) { throw "a Bridge $($app.Id) não fechou depois do taskkill." }
  }
}
