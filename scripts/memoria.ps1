$ErrorActionPreference = "Stop"
$exe = (Resolve-Path "tauri/target/release/bridge-host.exe").Path
$ways = @("embedded,all", "system,all", "embedded,one", "system,one", "embedded,one,web", "system,one,web")
function Get-Private([int]$Id) {
  $row = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess = $Id" -Property WorkingSetPrivate
  [double]$row.WorkingSetPrivate / 1MB
}
foreach ($round in 1..3) {
  foreach ($way in $(if ($round -eq 2) { $ways[5..0] } else { $ways })) {
    foreach ($cache in @("fria", "quente")) {
      if ($cache -eq "fria") { & certutil -urlcache * delete | Out-Null }
      $env:KB_TRY = $way
      $log = Join-Path $env:RUNNER_TEMP "one.log"
      $it = Start-Process -FilePath $exe -ArgumentList "--weigh" -PassThru -NoNewWindow -RedirectStandardError $log -RedirectStandardOutput "$log.out"
      $seen = @()
      foreach ($n in 1..20) {
        Start-Sleep -Seconds 2
        if ($it.HasExited) { throw "fechou: $(Get-Content $log -Raw)" }
        $seen += Get-Private $it.Id
      }
      $start = ($seen[0..4] | Measure-Object -Maximum).Maximum
      $later = ($seen[10..19] | Measure-Object -Maximum).Maximum
      $mods = (Get-Process -Id $it.Id).Modules.ModuleName | Where-Object { $_ -match "crypt32|cryptnet|winhttp|webio|wininet" }
      $web = @(Select-String -LiteralPath $log -Pattern "web: Ok" -ErrorAction SilentlyContinue).Count
      Write-Output ("volta {0} | {1,-17} | {2,-6} | pico 0-10 s {3:0.0} | pico 20-40 s {4:0.0} | fim {5:0.0} MB | web {6} | {7}" -f $round, $way, $cache, $start, $later, $seen[-1], $web, ($mods -join " "))
      if ($round -eq 1 -and $cache -eq "fria") { & certutil -urlcache | Select-String -Pattern "^\s*https?://" | ForEach-Object { "  foi buscar: " + $_.Line.Trim() } }
      Stop-Process -Id $it.Id -Force
      $it.WaitForExit(5000) | Out-Null
    }
  }
}
