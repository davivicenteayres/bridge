$ErrorActionPreference = "Stop"
$exe = (Resolve-Path "tauri/target/release/bridge-host.exe").Path
function Open-Host([string]$Mode) {
  $start = [System.Diagnostics.ProcessStartInfo]::new($exe, $Mode)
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
foreach ($mode in "--weigh", "--weigh-alone") {
  foreach ($cache in $(if ($mode -eq "--weigh") { "fria", "quente" } else { , "sem rede" })) {
    if ($cache -eq "fria") { & certutil -urlcache * delete | Out-Null }
    $it = Open-Host $mode
    try {
      $until = if ($mode -eq "--weigh") { "servidor da pesagem respondeu" } else { "aberto." }
      Watch-Host $it 30 $until | Write-Output
      if ($it.HasExited) { throw "$mode fechou com $($it.ExitCode)" }
      Write-Output "=== $mode, memória de certificados $cache"
      & ./scripts/weigh-tauri.ps1 -Running $it.Id -MaxMB 500
      if ($LASTEXITCODE -ne 0) { throw "a pesagem falhou" }
    }
    finally { Close-Host $it }
  }
}
if ($env:KB_AUTHORITY -ne "1") { exit 0 }
$hostsFile = "$env:SystemRoot\System32\drivers\etc\hosts"
$before = Get-Content -LiteralPath $hostsFile -Raw
& certutil -urlcache * delete | Out-Null
$it = Open-Host "--weigh"
try { Write-Output "=== autoridade a responder"; Watch-Host $it 40 | Write-Output } finally { Close-Host $it }
$asked = @(& certutil -urlcache | Select-String -Pattern "https?://([^/\s]+)" | ForEach-Object { $_.Matches[0].Groups[1].Value } | Sort-Object -Unique)
Write-Output "a quem o Windows perguntou: $($asked -join ', ')"
if ($asked.Count -eq 0) { throw "não perguntou a ninguém, e assim a prova não prova nada" }
foreach ($way in "recusa na hora", "silêncio") {
  $place = if ($way -eq "silêncio") { "10.255.255.1" } else { "127.0.0.1" }
  Set-Content -LiteralPath $hostsFile -Value ($before + "`r`n" + (($asked | ForEach-Object { "$place $_" }) -join "`r`n")) -Encoding ascii
  Clear-DnsClientCache
  foreach ($round in 1, 2) {
    & certutil -urlcache * delete | Out-Null
    $it = Open-Host "--weigh"
    try { Write-Output "=== autoridade fora, $way, volta $round"; Watch-Host $it 150 | Write-Output } finally { Close-Host $it }
    $reached = @(& certutil -urlcache | Select-String -Pattern "https?://")
    Write-Output "na memória do Windows depois: $($reached.Count) endereços"
  }
}
Set-Content -LiteralPath $hostsFile -Value $before -Encoding ascii
exit 0
