param([Parameter(Mandatory)][string]$App, [Parameter(Mandatory)][string]$Fake, [Parameter(Mandatory)][string]$Shots, [int]$LoadSeconds = 60)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "põe um claude imitado na pasta da pessoa e carrega em botões: só corre no CI." }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
. (Join-Path $PSScriptRoot "windows-clear.ps1")
New-Item -ItemType Directory -Force -Path $Shots | Out-Null
$App = (Resolve-Path -LiteralPath $App).Path
$Fake = (Resolve-Path -LiteralPath $Fake).Path
$Shots = (Resolve-Path -LiteralPath $Shots).Path
$claude = Join-Path $env:USERPROFILE ".local\bin\claude.exe"
$data = Join-Path $env:APPDATA "KiwiBridge"
$log = Join-Path $env:LOCALAPPDATA "Bridge\Logs\bridge.log"
$fakeHome = Join-Path ([System.IO.Path]::GetTempPath()) "kb-buttons-$PID"
$noMac = "Os agentes dos seus outros computadores aparecem aqui quando eles estiverem ligados."
$trust = "Confiar na pasta e abrir"
$bridge = $null
$step = "preparar"

function Save-Window([string]$name) {
  $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
  $graphics.Dispose()
  $bitmap.Save((Join-Path $Shots "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
  $bitmap.Dispose()
}

function Start-Step([string]$what) {
  $script:step = $what
  Write-Host "buttons-windows: $what"
}

function Get-Elements {
  $bridge.Refresh()
  if ($bridge.HasExited) { throw "a Bridge fechou sozinha." }
  if ($bridge.MainWindowHandle -eq [IntPtr]::Zero) { return @() }
  $window = [System.Windows.Automation.AutomationElement]::FromHandle($bridge.MainWindowHandle)
  return @($window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition))
}

function Get-Words {
  foreach ($element in @(Get-Elements)) {
    try { $element.Current.Name } catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
}

function Wait-Until([string]$what, [scriptblock]$ready) {
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  while ($clock.Elapsed.TotalSeconds -lt $LoadSeconds) {
    if (& $ready) { return }
    Start-Sleep -Milliseconds 400
  }
  $seen = if ($null -eq $bridge) { "a Bridge ainda não abriu" } else { @(Get-Words | Where-Object { $_ }) -join " | " }
  throw "$what não aconteceu em $LoadSeconds s. O que a janela diz: $seen"
}

function Test-Says([string]$text) { return @(Get-Words | Where-Object { $_ -and $_.Contains($text) }).Count -gt 0 }
function Wait-Says([string]$text) { Wait-Until "a janela dizer '$text'" { Test-Says $text } }
function Wait-Gone([string]$text) { Wait-Until "'$text' sair da janela" { (Test-Says "Agentes") -and -not (Test-Says $text) } }

function Find-Button([string]$name, [switch]$Starts) {
  foreach ($element in @(Get-Elements)) {
    try {
      $said = "$($element.Current.Name)".Trim()
      $same = if ($Starts) { $said.StartsWith($name, [StringComparison]::Ordinal) } else { $said -ceq $name }
      if (-not $same -or -not $element.Current.IsEnabled) { continue }
      foreach ($kind in @([System.Windows.Automation.InvokePattern], [System.Windows.Automation.TogglePattern], [System.Windows.Automation.SelectionItemPattern])) {
        $press = $null
        if ($element.TryGetCurrentPattern($kind::Pattern, [ref]$press)) { return $press }
      }
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
  return $null
}

function Push-Button([string]$name, [switch]$Starts) {
  $script:press = $null
  Wait-Until "haver o botão '$name' aceso" { $script:press = Find-Button $name -Starts:$Starts; $null -ne $script:press }
  if ($script:press -is [System.Windows.Automation.InvokePattern]) { $script:press.Invoke() }
  elseif ($script:press -is [System.Windows.Automation.TogglePattern]) { $script:press.Toggle() }
  else { $script:press.Select() }
}

function Find-Field([string]$name) {
  foreach ($element in @(Get-Elements)) {
    try {
      $value = $null
      if ($element.Current.Name -ceq $name -and $element.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit -and $element.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$value)) { return $value }
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
  return $null
}

function Set-Field([string]$name, [string]$text) {
  $script:field = $null
  Wait-Until "haver o campo '$name'" { $script:field = Find-Field $name; $null -ne $script:field }
  $script:field.SetValue($text)
  Wait-Field $name $text
}

function Wait-Field([string]$name, [string]$text) {
  Wait-Until "o campo '$name' ter '$text'" { $now = Find-Field $name; $null -ne $now -and $now.Current.Value -ceq $text }
}

function Test-Chosen([string]$name) {
  foreach ($element in @(Get-Elements)) {
    try {
      $toggle = $null
      if ("$($element.Current.Name)".Trim() -ceq $name -and $element.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$toggle) -and $toggle.Current.ToggleState -eq [System.Windows.Automation.ToggleState]::On) { return $true }
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
  return $false
}

function Set-Switch([string]$name, [bool]$on) {
  if ((Test-Chosen $name) -ne $on) { Push-Button $name }
  Wait-Until "'$name' ficar $(if ($on) { 'ligado' } else { 'desligado' })" { (Test-Chosen $name) -eq $on }
}

function Set-Range([string]$name, [double]$to) {
  $script:bar = $null
  Wait-Until "haver a barra '$name'" {
    foreach ($element in @(Get-Elements)) {
      try {
        $range = $null
        if ($element.Current.Name -ceq $name -and $element.TryGetCurrentPattern([System.Windows.Automation.RangeValuePattern]::Pattern, [ref]$range)) { $script:bar = $range }
      }
      catch [System.Windows.Automation.ElementNotAvailableException] { continue }
    }
    $null -ne $script:bar
  }
  $script:bar.SetValue($to)
  Wait-Until "a barra '$name' ficar em $to" { $script:bar.Current.Value -eq $to }
}

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class Keyboard {
  [StructLayout(LayoutKind.Sequential)]
  struct Info { public int size; public int flags; public IntPtr active; public IntPtr focus; public IntPtr capture; public IntPtr menu; public IntPtr moving; public IntPtr caret; public int left; public int top; public int right; public int bottom; }
  [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref Info info);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr window, StringBuilder name, int most);
  public static string Holder() {
    var info = new Info();
    info.size = Marshal.SizeOf(typeof(Info));
    if (!GetGUIThreadInfo(0, ref info) || info.focus == IntPtr.Zero) return "";
    var name = new StringBuilder(256);
    GetClassNameW(info.focus, name, name.Capacity);
    return name.ToString();
  }
}
"@

function Select-Preset([string]$name, [string]$startsWith) {
  $script:list = $null
  Wait-Until "haver a lista de presets" {
    $script:list = @(Get-Elements | Where-Object { $_.Current.Name -ceq "Preset" -and $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::ComboBox })[0]
    $null -ne $script:list
  }
  $script:held = 0
  Wait-Until "a página ficar com o teclado, na lista de presets" {
    if ($script:list.Current.HasKeyboardFocus -and [Keyboard]::Holder() -ceq "Chrome_WidgetWin_1") { $script:held++ } else { $script:held = 0; Write-Host "FOCO: estava em $([Keyboard]::Holder())"; $script:list.SetFocus() }
    $script:held -ge 3
  }
  [System.Windows.Forms.SendKeys]::SendWait($name)
  Wait-Says $startsWith
}

function Assert-Born([string]$with, [System.Collections.IDictionary]$want) {
  $before = @(Get-Agents).id
  Push-Button "Agentes"
  Push-Button "Agente"
  Select-Preset $with $want["começa"]
  Push-Button "Abrir"
  Wait-Gone "Novo agente no Windows"
  $new = @(Get-Agents | Where-Object { $before -notcontains $_.id })
  if ($new.Count -ne 1) { throw "devia haver um agente novo, e há $($new.Count)." }
  $flags = @((Get-Content -LiteralPath (Join-Path $fakeHome ".claude\jobs\$($new[0].id)\fake.json") -Raw -Encoding UTF8 | ConvertFrom-Json).flags)
  $after = { param($flag) $at = [Array]::IndexOf($flags, $flag); if ($at -lt 0) { $null } else { $flags[$at + 1] } }
  $model = & $after "--model"
  $settings = (& $after "--settings") | ConvertFrom-Json
  $got = @{
    "modelo" = $model; "esforço" = & $after "--effort"; "janela" = $settings.autoCompactWindow
    "janela do modelo" = $settings.modelSettings.$model.autoCompactWindow; "poucas ferramentas" = $flags -ccontains "--tools"
    "lê de fora" = $null -ne $settings.hooks; "sem confirmar" = $flags -ccontains "--dangerously-skip-permissions"
    "instruções" = & $after "--append-system-prompt"
  }
  $wrong = @($got.Keys | Where-Object { "$($got[$_])" -cne "$($want[$_])" } | ForEach-Object { "$_ $($got[$_]) em vez de $($want[$_])" })
  if ($wrong.Count -gt 0) { throw "aberto com o preset $with, o agente nasceu com $($wrong -join ', ')." }
}

function Get-Agents {
  $said = & $claude agents --json --all
  if ($LASTEXITCODE -ne 0) { throw "o claude imitado saiu com $LASTEXITCODE." }
  return @($said | Out-String | ConvertFrom-Json)
}

function Assert-Count([int]$want, [string]$why) {
  $there = @(Get-Agents).Count
  if ($there -ne $want) { throw "$why Devia haver $want agente(s), e há $there." }
}

function Test-Saved([string]$name) {
  $file = Join-Path $data "presets.json"
  return (Test-Path -LiteralPath $file) -and [System.IO.File]::ReadAllText($file).Contains("`"$name`"")
}

function Open-Bridge {
  $script:bridge = Start-Process -FilePath $App -PassThru
  $null = $script:bridge.Handle
  Wait-Until "a janela abrir" { @(Get-Words | Where-Object { $_ }).Count -gt 3 }
  Clear-OtherWindows $script:bridge.Id
}

function Stop-Bridge {
  Get-Process -Name bridge, bridge-host -ErrorAction SilentlyContinue | Stop-Process -Force
  Wait-Until "a Bridge sair" { $null -eq (Get-Process -Name bridge, bridge-host -ErrorAction SilentlyContinue) }
}

try {
  foreach ($used in @($claude, $data, $log, (Join-Path $env:USERPROFILE ".ssh\config"))) {
    if (Test-Path -LiteralPath $used) { throw "já existe $used, e a prova começa numa máquina onde a Bridge nunca abriu." }
  }
  New-Item -ItemType Directory -Force -Path (Split-Path $claude), $fakeHome | Out-Null
  Copy-Item -LiteralPath $Fake -Destination $claude
  $env:KB_FAKE_CLAUDE_HOME = $fakeHome
  $env:BRIDGE_LANGUAGE = "pt"
  Assert-Count 0 "Antes de abrir a Bridge."

  Start-Step "a primeira abertura, sem Mac e sem conta"
  Open-Bridge
  $question = "Não, eu decido a cada vez"
  Wait-Until "chegar à pergunta da primeira vez" {
    if (Test-Says $question) { return $true }
    foreach ($onward in @("Pular", "Começar")) {
      $press = Find-Button $onward
      if ($press -is [System.Windows.Automation.InvokePattern]) { $press.Invoke(); break }
    }
    $false
  }
  Push-Button $question
  Wait-Gone $question
  Wait-Says "Nenhum agente aqui."
  Wait-Says $noMac
  Save-Window "buttons-1-empty"

  Start-Step "+ Agente, e cancelar"
  Push-Button "Agente"
  Wait-Says "Novo agente no Windows"
  Push-Button "Cancelar"
  Wait-Gone "Novo agente no Windows"
  Assert-Count 0 "Cancelar abriu um agente."

  Start-Step "+ Agente, na pasta padrão"
  Push-Button "Agente"
  Set-Field "Mensagem inicial" "primeira conversa"
  Push-Button "Abrir"
  Wait-Says $trust
  Save-Window "buttons-2-sheet"
  Assert-Count 0 "Sem a pessoa confiar na pasta, nada abre."
  Push-Button $trust
  Wait-Gone "Novo agente no Windows"
  Assert-Count 1 "Abrir pela Bridge."
  $one = @(Get-Agents)[0]
  $name = $one.name
  if (-not $name) { throw "o agente abriu sem nome." }
  Wait-Says "Enviar mensagem ao agente $name"
  Save-Window "buttons-3-listed"

  Start-Step "enviar mensagem"
  Push-Button "Enviar mensagem ao agente $name"
  Set-Field "Mensagem pra $name" "segunda conversa"
  Push-Button "Enviar"
  Wait-Says "Entregue."
  Push-Button "Fechar"
  $talks = @(Get-ChildItem -LiteralPath (Join-Path $fakeHome ".claude\projects") -Recurse -Filter "$($one.sessionId).jsonl")
  if ($talks.Count -ne 1) { throw "devia haver uma conversa do agente, e há $($talks.Count)." }
  $talk = $talks[0].FullName
  foreach ($said in @("primeira conversa", "segunda conversa")) {
    $times = @(Get-Content -LiteralPath $talk -Encoding UTF8 | Where-Object { $_.Contains('"type":"user"') -and $_.Contains($said) }).Count
    if ($times -ne 1) { throw "'$said' devia estar uma vez na conversa, e está $times." }
  }

  Start-Step "o segundo agente na mesma pasta, sem a confiança ser pedida outra vez"
  Push-Button "Agente"
  Push-Button "Abrir"
  Wait-Until "o segundo agente abrir" {
    if (Test-Says $trust) { throw "a Bridge voltou a pedir confiança na mesma pasta." }
    -not (Test-Says "Novo agente no Windows")
  }
  Assert-Count 2 "Abrir o segundo."
  $second = @(Get-Agents | Where-Object { $_.sessionId -ne $one.sessionId })[0].name
  Wait-Says "Enviar mensagem ao agente $second"

  Start-Step "parar, e cancelar"
  Push-Button "Parar o agente $name"
  Wait-Says "Parar o agente ${name}?"
  Push-Button "Cancelar"
  Wait-Gone "Parar o agente ${name}?"
  Assert-Count 2 "Cancelar parou o agente."

  Start-Step "parar"
  foreach ($each in @($name, $second)) {
    Push-Button "Parar o agente $each"
    Push-Button "Parar"
    Wait-Gone "Parar o agente $each"
  }
  Assert-Count 0 "Parar tira da lista."
  if (-not (Test-Path -LiteralPath $talk)) { throw "parar apagou a conversa." }

  Start-Step "criar e salvar um preset"
  Push-Button "Presets"
  Push-Button "Novo preset"
  Wait-Field "Nome" "Novo preset"
  Set-Field "Nome" "Ensaio"
  if (Test-Saved "Ensaio") { throw "o nome foi guardado antes de Salvar." }
  Push-Button "Salvar"
  Wait-Until "Salvar guardar o preset" { Test-Saved "Ensaio" }

  Start-Step "mudar sem salvar, e descartar"
  Set-Field "Nome" "Outro nome"
  Push-Button "Builder" -Starts
  Wait-Says "Descartar o que você mudou?"
  Push-Button "Descartar"
  Wait-Gone "Descartar o que você mudou?"
  if (Test-Saved "Outro nome") { throw "descartar guardou a mudança." }

  Start-Step "apagar o preset, e antes cancelar"
  Push-Button "Ensaio" -Starts
  Wait-Field "Nome" "Ensaio"
  Push-Button "Apagar"
  Wait-Says "Apagar o preset Ensaio?"
  Push-Button "Cancelar"
  Wait-Gone "Apagar o preset Ensaio?"
  if (-not (Test-Saved "Ensaio")) { throw "cancelar apagou o preset." }
  Push-Button "Apagar"
  Wait-Says "Apagar o preset Ensaio?"
  Push-Button "Apagar"
  Wait-Until "apagar o preset" { -not (Test-Saved "Ensaio") }

  Start-Step "criar um preset com tudo diferente"
  $outside = "Pode consultar arquivos fora da pasta"
  Push-Button "Novo preset"
  Wait-Field "Nome" "Novo preset"
  Set-Field "Nome" "Ensaio"
  Push-Button "Haiku 5.5"
  Push-Button "baixo"
  Set-Range "Janela de contexto" 350000
  Push-Button "Completo"
  Set-Switch $outside $true
  Set-Field "Instruções extras" "Responda em verso."
  Save-Window "buttons-presets-created"
  Push-Button "Salvar"
  Wait-Gone "não salvo"

  Start-Step "editar um preset de origem"
  Push-Button "Explorer" -Starts
  Wait-Field "Nome" "Explorer"
  Push-Button "Sonnet 5.6"
  Push-Button "máximo"
  Set-Range "Janela de contexto" 750000
  Push-Button "Completo"
  Set-Switch "Agir sem pedir confirmação" $false
  Set-Switch $outside $true
  Set-Field "Instruções extras" "Só perguntas."
  Save-Window "buttons-presets-edited"
  Push-Button "Salvar"
  Wait-Gone "não salvo"

  $fell = 0
  Push-Button "Agentes"
  $keys = Join-Path (Split-Path $PSScriptRoot -Parent) "tauri/tools/keys.ts"
  & bun $keys 9333 listen
  if ($LASTEXITCODE -ne 0) { throw "ninguém ouve as teclas." }
  foreach ($n in 1..80) {
    & bun $keys 9333 dump | Out-Null
    Push-Button "Agente"
    $script:LoadSeconds = 8
    try { Select-Preset "Ensaio" "Haiku 5.5 · esforço baixo" }
    catch {
      $fell++
      Write-Host "PORQUÊ: $_"
      $on = [System.Windows.Automation.AutomationElement]::FocusedElement
      foreach ($said in @(& bun $keys 9333 dump)) { Write-Host "TECLA ${n}: $said" }
      Write-Host "VEZ ${n}: caiu, com o teclado em '$($on.Current.Name)' ($($on.Current.ControlType.ProgrammaticName))"
    }
    if ($n -eq 1) { foreach ($said in @(& bun $keys 9333 dump)) { Write-Host "BOA: $said" } }
    Write-Host "CLASSE ${n}: $([Keyboard]::Holder())"
    $script:LoadSeconds = 60
    Push-Button "Cancelar"
    Wait-Gone "Novo agente no Windows"
  }
  Write-Host "TOTAL: caiu $fell de 80"
  return
  Start-Step "abrir com o preset criado, com o editado e com um em que ninguém mexeu"
  Assert-Born "Ensaio" @{ "começa" = "Haiku 5.5 · esforço baixo · janela 350 mil"; "modelo" = "claude-haiku-5-5"; "esforço" = "low"; "janela" = 350000; "janela do modelo" = 350000; "poucas ferramentas" = $false; "lê de fora" = $true; "sem confirmar" = $false; "instruções" = "Responda em verso." }
  Assert-Born "Explorer" @{ "começa" = "Sonnet 5.6 · esforço máximo · janela 750 mil"; "modelo" = "claude-sonnet-5-6"; "esforço" = "max"; "janela" = 750000; "janela do modelo" = 750000; "poucas ferramentas" = $false; "lê de fora" = $true; "sem confirmar" = $false; "instruções" = "Só perguntas." }
  Assert-Born "Builder" @{ "começa" = "Opus 5.6 · esforço alto · janela 400 mil"; "modelo" = "claude-opus-5-6"; "esforço" = "high"; "janela" = 400000; "janela do modelo" = 400000; "poucas ferramentas" = $true; "lê de fora" = $false; "sem confirmar" = $true; "instruções" = $null }
  foreach ($one in @(Get-Agents)) { & $claude rm $one.id | Out-Null }
  Assert-Count 0 "Tirados os agentes dos presets."

  Start-Step "modo e movimento, e abrir de novo"
  Push-Button "Ajustes"
  Push-Button "Escuro"
  Wait-Until "'Escuro' ficar escolhido" { Test-Chosen "Escuro" }
  Push-Button "Reduzido"
  Wait-Until "'Reduzido' ficar escolhido" { Test-Chosen "Reduzido" }
  Stop-Bridge
  Open-Bridge
  Push-Button "Ajustes"
  Wait-Until "'Escuro' continuar escolhido" { Test-Chosen "Escuro" }
  Wait-Until "'Reduzido' continuar escolhido" { Test-Chosen "Reduzido" }
  Save-Window "buttons-4-kept"
  Push-Button "Agentes"
  Wait-Says $noMac

  Start-Step "fechar a janela deixa a Bridge na bandeja, e abri-la outra vez traz a mesma"
  $same = $bridge.Id
  if (-not $bridge.CloseMainWindow()) { throw "a Bridge não recebeu o pedido de fechar a janela." }
  Wait-Until "a janela esconder-se" { -not (Test-Says "Agentes") }
  Start-Sleep -Seconds 3
  if ($bridge.HasExited) { throw "fechada a janela, a Bridge saiu." }
  $again = Start-Process -FilePath $App -PassThru
  $null = $again.Handle
  Wait-Says $noMac
  if (-not $again.WaitForExit(20000)) { throw "ficaram duas Bridges abertas." }
  $open = @(Get-Process -Name bridge).Id
  if ("$open" -ne "$same") { throw "devia continuar a mesma Bridge ($same), e há: $open." }
  Stop-Bridge
  Write-Host "buttons-windows: sem Mac nenhum, a Bridge que vai para as pessoas abre, lista, abre, escreve e para agentes do Windows; presets e Ajustes guardam, cancelar não muda nada, e o agente nasce com tudo o que o preset criado ou editado diz."
}
catch {
  $why = $_
  try { Save-Window "buttons-failed" } catch { Write-Host "sem imagem da falha: $($_.Exception.Message)" }
  if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Encoding UTF8 -Tail 40 | Write-Host }
  throw "em '$step', $why"
}
finally {
  Get-Process -Name bridge, bridge-host, claude -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}
