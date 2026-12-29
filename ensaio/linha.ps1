$env:Path = ($env:Path -split ";" | Where-Object { $_ -and -not (Test-Path "$_\ps.exe") -and -not (Test-Path "$_\claude.exe") }) -join ";"
Get-CimInstance Win32_Process -Filter "Name='kiwi.exe'" | Where-Object { $_.CommandLine -match "\sdaemon\s*$" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
Start-Process "$env:USERPROFILE\.kiwi\bin\kiwi.exe" daemon -WindowStyle Hidden
