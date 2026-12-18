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

$policy = "HKCU:\Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
$madePolicy = -not (Test-Path -LiteralPath $policy)
if ($madePolicy) { New-Item -Path $policy -Force | Out-Null }
New-ItemProperty -LiteralPath $policy -Name "bridge.exe" -Value "--remote-debugging-port=$port" -PropertyType String -Force | Out-Null
function Remove-Policy {
  Remove-ItemProperty -LiteralPath $policy -Name "bridge.exe" -ErrorAction SilentlyContinue
  if ($madePolicy) { Remove-Item -LiteralPath $policy -Force -ErrorAction SilentlyContinue }
}

try {
  $start = [System.Diagnostics.ProcessStartInfo]::new($exe)
  $start.ArgumentList.Add("--demo")
  $start.UseShellExecute = $false
  $app = [System.Diagnostics.Process]::Start($start)
} catch {
  # Sem a Bridge aberta não há trace, e o registro volta como estava antes de o erro subir.
  Remove-Policy
  throw
}

function Get-PortWords {
  $browsers = @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" -ErrorAction SilentlyContinue |
      Where-Object { $_.CommandLine -notmatch '--type=' })
  $lines = @("processos do WebView2 sem --type (o navegador): $($browsers.Count).")
  foreach ($browser in $browsers) {
    $asked = if ($browser.CommandLine -match '--remote-debugging-port=(\d+)') { "pediu a porta $($Matches[1])" } else { "sem --remote-debugging-port" }
    $listening = @(Get-NetTCPConnection -State Listen -OwningProcess $browser.ProcessId -ErrorAction SilentlyContinue |
        ForEach-Object { "$($_.LocalAddress):$($_.LocalPort)" })
    $profile = if ($browser.CommandLine -match '--user-data-dir="?([^"]+)"?') { $Matches[1] } else { "nenhuma" }
    $ours = if ($profile -like "*bridge-demo-$($app.Id)*") { "é a pasta desta demonstração" } else { "NÃO é a pasta desta demonstração (bridge-demo-$($app.Id))" }
    $lines += "pid $($browser.ProcessId) (pai $($browser.ParentProcessId), a Bridge é $($app.Id)): $asked; escuta em: $(if ($listening.Count -gt 0) { $listening -join ', ' } else { 'nada' }); --user-data-dir: $profile, que $ours."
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
  if ($app.HasExited) { throw "a Bridge fechou sozinha durante o trace (saída $($app.ExitCode))." }
  if ($code -ne 0) { throw "o trace de fluidez recusou a Bridge (saída $code): o motivo está nas linhas acima.`n$(Get-PortWords)" }
  Write-Output "o trace de fluidez passou, com a porta de depuração só em 127.0.0.1, pedida pela política do WebView2 pro bridge.exe só durante este passo. Os traces e o numeros.json estão em $out."
} finally {
  Remove-Policy
  if (-not $app.HasExited) {
    & taskkill /PID $app.Id /T /F | Out-Null
    if (-not $app.WaitForExit(10000)) { throw "a Bridge $($app.Id) não fechou depois do taskkill." }
  }
}
