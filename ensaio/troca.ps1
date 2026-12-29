& {
  $ErrorActionPreference = "Stop"
  $env:Path = ($env:Path -split ";" | Where-Object { $_ -and -not (Test-Path "$_\ps.exe") -and -not (Test-Path "$_\claude.exe") }) -join ";"
  $k = "$env:USERPROFILE\.kiwi"; $exe = "$k\bin\kiwi.exe"; $novo = "$k\bin\novo.exe"; $antes = "$k\bin\antes-$(Get-Date -Format HHmmss).exe"
  function Hubs { @(Get-CimInstance Win32_Process -Filter "Name='kiwi.exe'" | Where-Object { $_.CommandLine -match "\sdaemon\s*$" }) }
  curl.exe -fsSL -o $novo https://github.com/kiwi-init/channels/releases/download/v2026.12.12/kiwi-windows-x64.exe
  if ((Get-FileHash $novo).Hash -ne "9f16baa3c3b2d19016a1022895ab24e9dcb1ca4d781984412e88c861cf96d51c") { throw "O download veio errado. Nada mudou." }
  Move-Item $exe $antes
  $ok = $false
  for ($i = 0; $i -lt 5 -and -not $ok; $i++) {
    Set-Content "$k\daemon.spawning" 0
    Hubs | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    if (Test-Path $novo) { Move-Item $novo $exe }
    $meu = Start-Process $exe daemon -WindowStyle Hidden -PassThru
    Start-Sleep 10
    $vivos = @(Hubs)
    $ok = $vivos.Count -eq 1 -and $vivos[0].ProcessId -eq $meu.Id
  }
  "kiwi $(& $exe --version) | daemon certo: $ok"
}
