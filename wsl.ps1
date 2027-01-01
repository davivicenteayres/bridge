$env:WSL_UTF8 = "1"
function Say($what) { Write-Host "=== $what" }
Say "windows"; [Environment]::OSVersion.VersionString; (Get-CimInstance Win32_Processor | Select-Object -First 1).Name
Say "wsl antes"; wsl --version; wsl --status; wsl --list --verbose
$clock = [Diagnostics.Stopwatch]::StartNew()
Say "instalar"; wsl --install Ubuntu-24.04 --no-launch --web-download; "saiu $LASTEXITCODE em $($clock.Elapsed.TotalSeconds) s"
ubuntu2404.exe install --root 2>&1 | Select-Object -Last 3; "saiu $LASTEXITCODE em $($clock.Elapsed.TotalSeconds) s"
wsl --list --verbose
Say "linux"
(Get-Content -Raw wsl.sh) -replace "`r", "" | Set-Content -NoNewline "$env:RUNNER_TEMP\wsl.sh"
$inside = wsl -d Ubuntu-24.04 -u root -- wslpath -a ("$env:RUNNER_TEMP\wsl.sh" -replace '\\', '/')
wsl -d Ubuntu-24.04 -u root -- bash $inside; "saiu $LASTEXITCODE em $($clock.Elapsed.TotalSeconds) s"
Say "redes do windows"; Get-NetIPAddress -AddressFamily IPv4 | Format-Table InterfaceAlias, IPAddress, PrefixLength; Get-NetConnectionProfile | Format-Table InterfaceAlias, NetworkCategory; Get-NetFirewallProfile | Format-Table Name, Enabled, DefaultInboundAction
$there = (wsl -d Ubuntu-24.04 -u root -- hostname -I).Trim().Split(" ")[0]
Say "windows para o linux $there"; ping -n 2 $there; ping -n 2 -w 1500 10.77.0.2
