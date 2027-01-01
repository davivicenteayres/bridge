$env:WSL_UTF8 = "1"
function Say($what) { Write-Host "=== $what" }
Say "windows"; [Environment]::OSVersion.VersionString; (Get-CimInstance Win32_Processor | Select-Object -First 1).Name
Say "wsl antes"; wsl --version; wsl --status; wsl --list --verbose
$clock = [Diagnostics.Stopwatch]::StartNew()
Say "instalar"; wsl --install Ubuntu-24.04 --no-launch --web-download; "saiu $LASTEXITCODE em $($clock.Elapsed.TotalSeconds) s"
wsl --list --verbose
Say "linux"
(Get-Content -Raw wsl.sh) -replace "`r", "" | Set-Content -NoNewline "$env:RUNNER_TEMP\wsl.sh"
$inside = wsl -d Ubuntu-24.04 -u root -- wslpath -a ("$env:RUNNER_TEMP\wsl.sh" -replace '\\', '/')
wsl -d Ubuntu-24.04 -u root -- bash $inside; "saiu $LASTEXITCODE em $($clock.Elapsed.TotalSeconds) s"
Say "redes do windows"; Get-NetIPAddress -AddressFamily IPv4 | Format-Table InterfaceAlias, IPAddress, PrefixLength; Get-NetConnectionProfile | Format-Table InterfaceAlias, NetworkCategory; Get-NetFirewallProfile | Format-Table Name, Enabled, DefaultInboundAction
$there = (wsl -d Ubuntu-24.04 -u root -- hostname -I).Trim().Split(" ")[0]
Say "windows para o linux $there"; ping -n 2 $there; ping -n 2 -w 1500 10.77.0.2
Say "sem ser administrador"
$out = "$env:RUNNER_TEMP\basic.txt"
Set-Content -Encoding ascii "$env:RUNNER_TEMP\basic.cmd" "@echo off`r`nwsl -d Ubuntu-24.04 -u root -- /mnt/c/Windows/System32/whoami.exe /groups > $out 2>&1`r`nwsl -d Ubuntu-24.04 -u root -- sh -c `"id -u; printf 'pelo cano\n' | /mnt/c/Windows/System32/findstr.exe cano`" >> $out 2>&1`r`necho fim >> $out"
runas /trustlevel:0x20000 "cmd.exe /c $env:RUNNER_TEMP\basic.cmd"; "runas saiu $LASTEXITCODE"
for ($i = 0; $i -lt 60; $i++) { Start-Sleep 1; if ((Test-Path $out) -and (Select-String -Quiet "^fim" $out)) { break } }
Get-Content $out | Select-String "Label|Administrators|fim|cano|^0|rror"
exit 0
