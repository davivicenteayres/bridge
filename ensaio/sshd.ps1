$ErrorActionPreference = 'Stop'
if (-not (Get-Service sshd -ErrorAction SilentlyContinue)) {
  Add-WindowsCapability -Online -Name 'OpenSSH.Server~~~~0.0.1.0' | Out-Null
}
New-Item -Path 'HKLM:\SOFTWARE\OpenSSH' -Force | Out-Null
$shell = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
New-ItemProperty -Path 'HKLM:\SOFTWARE\OpenSSH' -Name DefaultShell -Value $shell -PropertyType String -Force | Out-Null
$ssh = Join-Path $env:USERPROFILE '.ssh'
New-Item -ItemType Directory -Force $ssh | Out-Null
$key = Join-Path $ssh 'id_ed25519'
& "$env:ProgramFiles\Git\usr\bin\ssh-keygen.exe" -q -t ed25519 -N '""' -f $key
if ($LASTEXITCODE -ne 0 -or -not (Test-Path "$key.pub")) { throw 'sem chave' }
$data = Join-Path $env:ProgramData 'ssh'
New-Item -ItemType Directory -Force $data | Out-Null
$admins = Join-Path $data 'administrators_authorized_keys'
[IO.File]::WriteAllText($admins, [IO.File]::ReadAllText("$key.pub"))
& icacls $admins /inheritance:r /grant '*S-1-5-32-544:F' /grant '*S-1-5-18:F' | Out-Null
Set-Service sshd -StartupType Manual
Restart-Service sshd
Get-Service sshd | Format-Table Name, Status
"PowerShell $($PSVersionTable.PSVersion)"
