$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "glass-line.ps1")
$failed = 0

function Test-Glass([string]$Want, [string]$What, [string]$Glass, [string[]]$Lines) {
  $app = Start-Process -FilePath "pwsh" -ArgumentList "-NoProfile", "-Command", "Start-Sleep -Seconds 30" -PassThru -WindowStyle Hidden
  $folder = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($app.Id)"
  try {
    if ($Lines.Count -gt 0) {
      New-Item -ItemType Directory -Path (Join-Path $folder "Logs") -Force | Out-Null
      Set-Content -LiteralPath (Join-Path $folder "Logs\bridge.log") -Encoding utf8 -Value $Lines
    }
    $got = try { Assert-Glass $app $Glass 1 | Out-Null; "passa" } catch { "falha" }
    if ($got -ne $Want) {
      Write-Output "  - a conferência do vidro devia dar '$Want' e deu '$got': $What"
      $script:failed++
    }
  }
  finally {
    if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
    if (Test-Path -LiteralPath $folder) { Remove-Item -LiteralPath $folder -Recurse -Force }
  }
}

$opened = "2026-12-18T10:00:00.000Z info app: A janela foi criada 120 ms depois do começo do .setup"
Test-Glass "passa" "a janela pegou o Mica" "mica" @("$opened (Mica).")
Test-Glass "passa" "a janela pegou o Acrylic" "acrylic" @("$opened (Acrylic).")
Test-Glass "falha" "pediu Mica e a janela abriu sem vidro" "mica" @("$opened (sem vidro).")
Test-Glass "falha" "pediu Acrylic e a janela pegou o Mica" "acrylic" @("$opened (Mica).")
Test-Glass "falha" "o log não tem a linha da janela" "mica" @("2026-12-18T10:00:00.000Z info app: Bridge abriu (pid 1).")
Test-Glass "falha" "nem o log existe" "mica" @()
if ($failed -gt 0) {
  Write-Output "test-glass-line: $failed caso(s) errado(s)."
  exit 1
}
Write-Output "test-glass-line: a medida com vidro só vale com a linha 'A janela foi criada' dizendo o vidro pedido; sem vidro, outro vidro ou sem a linha, ela falha."
