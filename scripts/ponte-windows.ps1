param([Parameter(Mandatory)][string]$Linux, [Parameter(Mandatory)][string]$Agent, [int]$LoadSeconds = 120)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "abre a Bridge como outro usuário, com chaves de mentira: só corre no CI." }
. (Join-Path $PSScriptRoot "windows-clear.ps1")
. (Join-Path $PSScriptRoot "window-hands.ps1")
$place = Split-Path $PSScriptRoot -Parent
$window = "$place\home\window"
$Shots = "$PSScriptRoot\shots"
$profileFolder = "$env:SystemDrive\Users\kb-person"
$silent = "Não responde agora"
$app = $null
New-Item -ItemType Directory -Force -Path $Shots | Out-Null

function Test-Words([scriptblock]$which) { @(Get-Words | Where-Object { $_ } | Where-Object $which).Count -gt 0 }

function Get-Buttons([string]$start) {
  foreach ($element in @(Get-Elements)) {
    try {
      $name = "$($element.Current.Name)".Trim()
      $isButton = $element.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button
      if ($isButton -and $name.StartsWith($start, [System.StringComparison]::Ordinal)) { [pscustomobject]@{ Name = $name; Element = $element } }
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
}

function Push-Seen([string]$start) {
  foreach ($button in @(Get-Buttons $start)) {
    $press = $null
    try {
      if ($button.Element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$press)) { $press.Invoke(); return $true }
      if ($button.Element.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$press)) { $press.Toggle(); return $true }
    }
    catch [System.Windows.Automation.ElementNotAvailableException], [System.Windows.Automation.ElementNotEnabledException] { continue }
  }
  return $false
}

function Test-Linux([string]$says, [string]$neverSays) {
  $names = @(Get-Buttons $Linux | ForEach-Object { $_.Name })
  @($names | Where-Object { $_.Contains($says) }).Count -gt 0 -and @($names | Where-Object { $_.Contains($neverSays) }).Count -eq 0
}

try {
  $known = "$profileFolder\AppData\Roaming\KiwiBridge\computers"
  New-Item -ItemType Directory -Force -Path $known | Out-Null
  foreach ($file in "computers.json", "you.json") { Set-Content -LiteralPath (Join-Path $known $file) -Value "{}" -NoNewline }
  $sets = @("USERNAME=kb-person", "BRIDGE_LANGUAGE=pt", "USERPROFILE=$profileFolder", "HOMEPATH=\Users\kb-person", "APPDATA=$profileFolder\AppData\Roaming", "LOCALAPPDATA=$profileFolder\AppData\Local", "TEMP=$profileFolder\AppData\Local\Temp", "TMP=$profileFolder\AppData\Local\Temp")
  $null = Start-Process -FilePath "$place\bin\person.exe" -ArgumentList (@("$place\home", "$($sets.Count)") + $sets + @("$PSScriptRoot\bridge.exe")) -WindowStyle Hidden -PassThru -RedirectStandardError "$PSScriptRoot\bridge-stderr.txt"
  $script:found = $null
  Wait-Until "a Bridge abrir" { $script:found = Get-Process -Name bridge -ErrorAction SilentlyContinue | Select-Object -First 1; $null -ne $script:found }
  $app = $script:found
  $null = $app.Handle
  Wait-Until "passar a primeira abertura" {
    $words = @(Get-Words)
    foreach ($name in @("Pular", "Começar", "Não, eu decido a cada vez")) {
      if ($words -ccontains $name) { $null = Push-Seen $name; return $false }
    }
    $words -ccontains "Agentes" -and $words -ccontains "Ponte"
  }
  Push-Button "Ponte"
  Wait-Until "o Linux na aba Ponte, com um agente" { Test-Linux "1 agente" $silent }
  Clear-OtherWindows $app.Id
  (Save-Window "ponte-1-linux").Dispose()
  Wait-Until "abrir o Linux" { Push-Seen $Linux }
  Wait-Until "o agente do Linux" { Test-Words { $_.Contains($Agent) } }
  (Save-Window "ponte-2-agent").Dispose()
  Set-Content -LiteralPath "$window\seen" -Value "" -NoNewline
  Wait-Until "com o Linux fechado, a aba dizer que ele não responde e deixar de contar o agente" { Test-Linux $silent "1 agente" }
  (Save-Window "ponte-3-gone").Dispose()
  Write-Host "ponte-windows: a janela verdadeira mostra um Linux só com terminal e o agente dele, e deixa de o contar quando ele se fecha."
}
catch {
  $why = $_
  try { (Save-Window "ponte-failed").Dispose() } catch { Write-Host "sem imagem da falha: $($_.Exception.Message)" }
  Write-Host "a correr: $((Get-Process -Name 'bridge*' -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name) $($_.Id)" }) -join ', ')"
  foreach ($log in "$PSScriptRoot\bridge-stderr.txt", "$profileFolder\AppData\Local\Bridge\Logs\bridge.log") {
    if (Test-Path -LiteralPath $log) { Write-Host "--- $log"; Get-Content -LiteralPath $log -Encoding UTF8 -Tail 60 | Write-Host }
  }
  throw $why
}
finally {
  if ($null -ne $app -and -not $app.HasExited) { Stop-Process -Id $app.Id -Force }
  Get-Process -Name "bridge-host", "bridge-host-real" -ErrorAction SilentlyContinue | Where-Object { "$($_.Path)".StartsWith($PSScriptRoot, [System.StringComparison]::OrdinalIgnoreCase) } | Stop-Process -Force -ErrorAction SilentlyContinue
}
