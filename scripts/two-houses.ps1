param([Parameter(Mandatory)][string]$Windows, [Parameter(Mandatory)][string]$Linux)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "instala um Linux, cria um usuário e confia num certificado de teste: só corre no CI." }
$env:WSL_UTF8 = "1"
$distro = "Ubuntu-24.04"
$name = "kb-person"
$place = Join-Path $env:SystemDrive "kb-two"
$hosts = Join-Path $env:SystemRoot "System32\drivers\etc\hosts"
$hostsBefore = [System.IO.File]::ReadAllBytes($hosts)
$bytes = [byte[]]::new(24)
[System.Security.Cryptography.RandomNumberGenerator]::Fill($bytes)
$secret = "aA1!" + [Convert]::ToBase64String($bytes)

function Invoke-Checked([string]$what, [scriptblock]$does) {
  & $does
  if ($LASTEXITCODE -ne 0) { throw "$what saiu com $LASTEXITCODE." }
}

New-Item -ItemType Directory -Force -Path "$place\bin", "$place\home", "$place\by-hand", "$place\nickname", "$place\linux", "$place\window" | Out-Null
try {
  New-LocalUser -Name $name -Password (ConvertTo-SecureString $secret -AsPlainText -Force) -AccountNeverExpires | Out-Null
  Add-LocalGroupMember -SID "S-1-5-32-545" -Member $name -ErrorAction SilentlyContinue
  Copy-Item -LiteralPath (Join-Path $Windows "bridge-host.exe"), (Join-Path $Windows "fake-claude.exe") -Destination "$place\bin"
  Copy-Item -LiteralPath (Join-Path $Windows "bridge.exe") -Destination "$place\window"
  Copy-Item -LiteralPath (Join-Path $Windows "keys-from-afar.exe") -Destination "$place\window\bridge-host.exe"
  Copy-Item -LiteralPath (Join-Path $Windows "bridge-host.exe") -Destination "$place\window\bridge-host-real.exe"
  Set-Content -LiteralPath "$place\window\home.txt" -Value "$place\home" -Encoding ascii -NoNewline
  foreach ($file in "ponte-windows.ps1", "join-windows.ps1", "window-hands.ps1", "windows-clear.ps1") { Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination "$place\window" }
  Copy-Item -Path (Join-Path $Linux "*") -Destination "$place\linux"
  Set-Content -LiteralPath "$place\bin\secret.txt" -Value $secret -Encoding ascii -NoNewline
  Invoke-Checked "o icacls do segredo" { icacls "$place\bin\secret.txt" /inheritance:r /grant "*S-1-5-32-544:F" "*S-1-5-18:F" /Q | Out-Null }
  foreach ($folder in "home", "by-hand", "nickname") { Invoke-Checked "o icacls da casa" { icacls "$place\$folder" /grant "${name}:(OI)(CI)M" /Q | Out-Null } }
  $csc = Join-Path $env:SystemRoot "Microsoft.NET\Framework64\v4.0.30319\csc.exe"
  Invoke-Checked "o csc" { & $csc /nologo "/out:$place\bin\person.exe" (Join-Path $PSScriptRoot "person.cs") }
  foreach ($file in "two-houses.sh", "two-houses-net.sh", "two-houses.caddy") {
    $text = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot $file)) -replace "`r", ""
    [System.IO.File]::WriteAllText("$place\linux\$file", $text)
  }
  Invoke-Checked "instalar o Ubuntu" { wsl --install $distro --no-launch --web-download }
  Invoke-Checked "a prova das duas casas" { wsl -d $distro -u root --cd / -- env GITHUB_ACTIONS=true bash /mnt/c/kb-two/linux/two-houses.sh }
}
finally {
  Get-Process -Name "bridge", "bridge-host", "bridge-host-real" -ErrorAction SilentlyContinue | Stop-Process -Force
  wsl --unregister $distro | Out-Null
  [System.IO.File]::WriteAllBytes($hosts, $hostsBefore)
  Remove-LocalUser -Name $name -ErrorAction SilentlyContinue
  Get-ChildItem Cert:\LocalMachine\Root | Where-Object { $_.Subject -like "*Caddy Local Authority*" } | Remove-Item
}
