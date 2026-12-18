param(
  [int]$WaitSeconds = 120,
  [ValidateSet("", "mica", "acrylic")]
  [string]$Glass = ""
)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "glass-line.ps1")
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root "tauri\target\release\bridge.exe"
$out = if ($Glass) { Join-Path $root "tauri\target\trace\$Glass" } else { Join-Path $root "tauri\target\trace" }
if (-not (Test-Path -LiteralPath $exe)) {
  throw "não achei $exe. Monte antes: cd tauri; bun run tauri build --bundles nsis"
}
if (Test-Path -LiteralPath $out) { Remove-Item -LiteralPath $out -Recurse -Force }
New-Item -ItemType Directory -Force -Path $out | Out-Null

$arguments = @("--demo", "--demo-trace")
if ($Glass) { $arguments += @("--demo-glass", $Glass) }
$app = Start-Process -FilePath $exe -ArgumentList $arguments -PassThru
$folder = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($app.Id)"
$log = Join-Path $folder "Logs\bridge.log"
function Get-Tail {
  if (Test-Path -LiteralPath $log) { return (Get-Content -LiteralPath $log -Encoding UTF8 -Tail 25) -join "`n" }
  return "nem o log ($log) existe."
}

try {
  if ($Glass) { Write-Output "vidro $($Glass): $(Assert-Glass $app $Glass)" }
  $found = $false
  for ($i = 0; $i -lt $WaitSeconds * 2 -and -not $found; $i++) {
    Start-Sleep -Milliseconds 500
    if ($app.HasExited) { throw "a demonstração fechou sozinha durante o trace (saída $($app.ExitCode)). O fim do log:`n$(Get-Tail)" }
    if (Test-Path -LiteralPath $log) {
      $stopped = Select-String -LiteralPath $log -SimpleMatch "Fluidez parou: " | Select-Object -Last 1
      if ($stopped) { throw "o trace de fluidez não terminou. $($stopped.Line)`nO fim do log:`n$(Get-Tail)" }
      $found = Select-String -LiteralPath $log -SimpleMatch "Fluidez: " -Quiet
    }
  }
  if (-not $found) { throw "em $WaitSeconds s a página não escreveu a linha 'Fluidez:' no log. O fim dele:`n$(Get-Tail)" }
  Copy-Item -LiteralPath $log -Destination (Join-Path $out "bridge.log")
  Push-Location (Join-Path $root "tauri")
  try {
    & bun trace/judge.ts (Join-Path $out "bridge.log") (Join-Path $out "numeros.json")
    $code = $LASTEXITCODE
  } finally {
    Pop-Location
  }
  if ($code -ne 0) { throw "o trace de fluidez recusou a Bridge$(if ($Glass) { " com o vidro $Glass" }) (saída $code): o motivo está nas linhas acima." }
  $which = if ($Glass) { " com o vidro $Glass" } else { "" }
  Write-Output "o trace de fluidez passou$($which): a página mediu a si mesma na demonstração e escreveu os números no log. O numeros.json está em $out."
} finally {
  if (-not $app.HasExited) {
    & taskkill /PID $app.Id /T /F | Out-Null
    if (-not $app.WaitForExit(10000)) { throw "a demonstração $($app.Id) não fechou depois do taskkill." }
  }
}
