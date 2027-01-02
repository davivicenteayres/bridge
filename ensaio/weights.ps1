param([string]$Out, [int]$Every = 30)
"utc`tpid`tkind`tMB`thandles" | Set-Content -LiteralPath $Out -Encoding UTF8
while ($true) {
  $app = @(Get-Process -Name bridge -ErrorAction SilentlyContinue)[0]
  if ($app) {
    $all = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name, CommandLine, HandleCount)
    $ours = @{ [int]$app.Id = "bridge" }
    do {
      $grew = $false
      foreach ($one in $all) {
        $id = [int]$one.ProcessId
        if ($ours.ContainsKey($id) -or -not $ours.ContainsKey([int]$one.ParentProcessId) -or $one.Name -notin "msedgewebview2.exe", "bridge-host.exe") { continue }
        $kind = if ($one.Name -eq "bridge-host.exe") { "host" } elseif ($one.CommandLine -match '--type=(\S+)') { $type = $Matches[1]; if ($one.CommandLine -match '--utility-sub-type=(\S+)') { "$type-$($Matches[1])" } else { $type } } else { "browser" }
        $ours[$id] = $kind; $grew = $true
      }
    } while ($grew)
    $now = [DateTime]::UtcNow.ToString("o")
    foreach ($row in Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate) {
      $id = [int]$row.IDProcess
      if ($ours.ContainsKey($id)) { "$now`t$id`t$($ours[$id])`t$([math]::Round($row.WorkingSetPrivate / 1MB, 1))`t$(@($all | Where-Object { $_.ProcessId -eq $id })[0].HandleCount)" | Add-Content -LiteralPath $Out -Encoding UTF8 }
    }
  }
  Start-Sleep -Seconds $Every
}
