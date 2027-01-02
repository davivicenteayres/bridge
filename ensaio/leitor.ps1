param([string]$Out, [int]$Read, [int]$Hold)
. (Join-Path (Split-Path $PSScriptRoot -Parent) "scripts\window-hands.ps1")
function Say([string]$what) { "$([DateTime]::UtcNow.ToString('o'))`t$what" | Add-Content -LiteralPath $Out -Encoding UTF8 }
do { Start-Sleep -Seconds 5; $app = @(Get-Process -Name bridge -ErrorAction SilentlyContinue)[0] } while (-not $app)
Start-Sleep -Seconds 300
Say "a ler"
$clock = [System.Diagnostics.Stopwatch]::StartNew(); $reads = 0; $words = 0
while ($clock.Elapsed.TotalMinutes -lt $Read) {
  foreach ($i in 1..12) { try { $words = @(Get-Words).Count; $reads++ } catch { Say "falhou: $($_.Exception.Message)" }; Start-Sleep -Milliseconds 300 }
  Start-Sleep -Seconds 30
}
Say "parado e aberto, $reads leituras, $words textos na última"
Start-Sleep -Seconds ($Hold * 60)
Say "fechado"
