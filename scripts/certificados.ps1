$ErrorActionPreference = "Stop"
function Open-Host([string]$Which) {
  $start = [System.Diagnostics.ProcessStartInfo]::new((Resolve-Path "dois/$Which.exe").Path, "--weigh")
  $start.UseShellExecute = $false
  $start.RedirectStandardInput = $true
  $start.RedirectStandardError = $true
  [System.Diagnostics.Process]::Start($start)
}
function Watch-Host([System.Diagnostics.Process]$It, [int]$Seconds, [string]$Until = "") {
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  $next = $It.StandardError.ReadLineAsync()
  $lines = @()
  while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
    if ($next.Wait(200)) {
      if ($null -eq $next.Result) { break }
      $lines += "{0,6:0.0} s  {1}" -f $clock.Elapsed.TotalSeconds, $next.Result
      if ($Until -and $next.Result -like "*$Until*") { break }
      $next = $It.StandardError.ReadLineAsync()
    }
  }
  return $lines
}
function Close-Host([System.Diagnostics.Process]$It) {
  if (-not $It.HasExited) { $It.Kill() }
  $It.WaitForExit(5000) | Out-Null
}
function Get-Asked { @(& certutil -urlcache | Select-String -Pattern "https?://([^/\s]+)" | ForEach-Object { $_.Matches[0].Groups[1].Value } | Sort-Object -Unique) }
function Measure-One([string]$Which, [string]$Words, [int]$Seconds) {
  & certutil -urlcache * delete | Out-Null
  $it = Open-Host $Which
  try {
    Write-Output "=== $Which, $Words"
    Watch-Host $it $Seconds | Write-Output
    $it.Refresh()
    Write-Output ("memória no pico {0:0.0} MB, fios {1}" -f ($it.PeakWorkingSet64 / 1MB), $it.Threads.Count)
  }
  finally { Close-Host $it }
}
Get-ChildItem dois | ForEach-Object { Write-Output "$($_.Name): $([math]::Round($_.Length / 1KB)) KB" }
Measure-One "depois" "autoridade a responder" 20
Write-Output "o depois perguntou a: $((Get-Asked) -join ', ') (vazio é ninguém)"
Measure-One "antes" "autoridade a responder" 20
$asked = @(Get-Asked)
Write-Output "o antes perguntou a: $($asked -join ', ')"
if ($asked.Count -eq 0) { throw "o antes não perguntou a ninguém, e assim a prova não prova nada" }
$hostsFile = "$env:SystemRoot\System32\drivers\etc\hosts"
$before = Get-Content -LiteralPath $hostsFile -Raw
Set-Content -LiteralPath $hostsFile -Value ($before + "`r`n" + (($asked | ForEach-Object { "10.255.255.1 $_" }) -join "`r`n")) -Encoding ascii
Clear-DnsClientCache
foreach ($round in 1..3) { foreach ($which in "antes", "depois") { Measure-One $which "silêncio, volta $round" 75 } }
Set-Content -LiteralPath $hostsFile -Value $before -Encoding ascii
exit 0
