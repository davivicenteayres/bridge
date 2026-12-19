$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "glass-line.ps1")
$failed = 0

function Test-Glass([string]$Want, [string]$What, [string]$Glass, [string[]]$Lines) {
  $app = Start-Process -FilePath "pwsh" -ArgumentList "-NoProfile", "-Command", "Start-Sleep -Seconds 30" -PassThru -WindowStyle Hidden
  $folder = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($app.Id)"
  try {
    if ($Lines.Count -gt 0) {
      New-Item -ItemType Directory -Path (Join-Path $folder "Logs") -Force | Out-Null
      $now = [DateTimeOffset]::UtcNow
      $stamps = @{ "{old}" = $now.AddMinutes(-3); "{new}" = $now.AddSeconds(1) }
      $written = $Lines | ForEach-Object {
        $line = $_.Replace("{pid}", "$($app.Id)")
        foreach ($key in $stamps.Keys) { $line = $line.Replace($key, $stamps[$key].ToString("yyyy-MM-ddTHH:mm:ss.fffZ", [System.Globalization.CultureInfo]::InvariantCulture)) }
        $line
      }
      Set-Content -LiteralPath (Join-Path $folder "Logs\bridge.log") -Encoding utf8 -Value $written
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

$opened = "info app: Bridge abriu (pid {pid})."
$window = "info app: A janela foi criada 120 ms depois do começo do .setup"
Test-Glass "passa" "a janela pegou o Mica" "mica" @("{new} $opened", "{new} $window (Mica).")
Test-Glass "passa" "a janela pegou o Acrylic" "acrylic" @("{new} $opened", "{new} $window (Acrylic).")
Test-Glass "falha" "pediu Mica e a janela abriu sem vidro" "mica" @("{new} $opened", "{new} $window (sem vidro).")
Test-Glass "falha" "pediu Acrylic e a janela pegou o Mica" "acrylic" @("{new} $opened", "{new} $window (Mica).")
Test-Glass "falha" "o log não tem a linha da janela" "mica" @("{new} $opened")
Test-Glass "falha" "nem o log existe" "mica" @()
Test-Glass "falha" "o pid foi reaproveitado e o log só tem a abertura antiga, que pegou o Acrylic" "acrylic" @("{old} $opened", "{old} $window (Acrylic).")
Test-Glass "passa" "a abertura antiga ficou sem vidro e a desta pegou o Acrylic" "acrylic" @("{old} $opened", "{old} $window (sem vidro).", "{new} $opened", "{new} $window (Acrylic).")
Test-Glass "falha" "a abertura antiga pegou o Acrylic e a desta ficou sem vidro" "acrylic" @("{old} $opened", "{old} $window (Acrylic).", "{new} $opened", "{new} $window (sem vidro).")
Test-Glass "falha" "a linha da janela é de outro pid" "mica" @("{new} info app: Bridge abriu (pid 1).", "{new} $window (Mica).")
if ($failed -gt 0) {
  Write-Output "test-glass-line: $failed caso(s) errado(s)."
  exit 1
}
Write-Output "test-glass-line: a medida com vidro só vale com a linha 'A janela foi criada' desta abertura (depois do 'abriu' com o pid e a hora dela) dizendo o vidro pedido; sem vidro, outro vidro, sem a linha ou com a linha de uma abertura antiga do mesmo pid, ela falha."
