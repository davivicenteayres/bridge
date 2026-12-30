param([Parameter(Mandatory)][string]$Folder)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "cria um usuário no Windows: só corre no CI." }
try {
  $chip = Get-Tpm
  Write-Output "TPM deste runner: presente $($chip.TpmPresent), pronto $($chip.TpmReady)."
}
catch { Write-Output "TPM deste runner: o Get-Tpm não respondeu: $($_.Exception.Message)" }
$name = "kb-person"
$bytes = [byte[]]::new(24)
[System.Security.Cryptography.RandomNumberGenerator]::Fill($bytes)
$secret = ConvertTo-SecureString ("aA1!" + [Convert]::ToBase64String($bytes)) -AsPlainText -Force
New-LocalUser -Name $name -Password $secret -AccountNeverExpires | Out-Null
try {
  Add-LocalGroupMember -SID "S-1-5-32-545" -Member $name -ErrorAction SilentlyContinue
  & icacls $Folder /grant "${name}:(OI)(CI)M" /Q | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "o icacls saiu com $LASTEXITCODE." }
  $run = Join-Path $Folder "run.cmd"
  $said = Join-Path $Folder "said.txt"
  $where = Join-Path $Folder "where.txt"
  Set-Content -LiteralPath $run -Encoding ascii -Value @(
    "@echo off",
    "echo herdado: %USERNAME% em %APPDATA% > `"$where`"",
    "set USERPROFILE=$env:SystemDrive\Users\$name",
    "set APPDATA=$env:SystemDrive\Users\$name\AppData\Roaming",
    "set LOCALAPPDATA=$env:SystemDrive\Users\$name\AppData\Local",
    "set KB_REAL_HOST=$Folder",
    "set KB_REAL_DATA=%APPDATA%",
    "`"$Folder\real_host.exe`" --ignored --nocapture > `"$said`" 2>&1",
    "exit /b %errorlevel%"
  )
  $who = [pscredential]::new("$env:COMPUTERNAME\$name", $secret)
  $ran = Start-Process -FilePath "$env:SystemRoot\System32\cmd.exe" -ArgumentList "/c", "`"$run`"" -WorkingDirectory $Folder -Credential $who -LoadUserProfile -PassThru
  $null = $ran.Handle
  if (-not $ran.WaitForExit(120000)) { & taskkill /PID $ran.Id /T /F | Out-Null; throw "não acabou em 2 min." }
  if (Test-Path -LiteralPath $where) { Get-Content -LiteralPath $where }
  if (Test-Path -LiteralPath $said) { Get-Content -LiteralPath $said }
  if ($ran.ExitCode -ne 0) { throw "saiu com $($ran.ExitCode)." }
  if (-not (Select-String -LiteralPath $said -SimpleMatch "1 passed" -Quiet)) { throw "o teste não correu." }
  if (Get-Process -Name "bridge-host" -ErrorAction SilentlyContinue) { throw "o bridge-host ficou aberto depois de a Bridge sair." }
}
finally {
  Remove-LocalUser -Name $name -ErrorAction SilentlyContinue
}
