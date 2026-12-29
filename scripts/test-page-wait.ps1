$ErrorActionPreference = "Stop"
Add-Type -AssemblyName WindowsBase
. (Join-Path $PSScriptRoot "page-wait.ps1")
$failed = 0
$folder = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-page-wait-$PID"
New-Item -ItemType Directory -Path $folder -Force | Out-Null
$log = Join-Path $folder "bridge.log"
$opened = [datetime]::Now
$culture = [System.Globalization.CultureInfo]::InvariantCulture

function Get-Line([double]$seconds, [string]$text) {
  return "$($opened.ToUniversalTime().AddSeconds($seconds).ToString("yyyy-MM-dd'T'HH:mm:ss.fff'Z'", $culture)) info app: $text"
}

function Test-Story([string]$What, [string[]]$Lines, [string[]]$Has, [string[]]$Lacks, [datetime]$Since = $opened) {
  [System.IO.File]::WriteAllLines($log, $Lines)
  $story = Get-PageStory $Since $log
  $missing = @($Has | Where-Object { -not $story.Contains($_) })
  $extra = @($Lacks | Where-Object { $story.Contains($_) })
  if ($missing.Count -gt 0 -or $extra.Count -gt 0) {
    Write-Output "  - $What. Faltou: $($missing -join ' / '). Sobrou: $($extra -join ' / '). O que saiu:`n$story"
    $script:failed++
  }
}

$old = Get-Line (-60) "a janela pediu o endereço do app de novo (pid 7, de uma demonstração velha)."
$new = Get-Line 2 "Bridge abriu (pid 7)."
$kick = Get-Line 12 "a janela pediu o endereço do app de novo: a página não começou em 10 s."
$empty = "não tem nenhuma linha"
Test-Story "só uma linha de antes da abertura (o pid de uma demonstração velha) não conta" @($old) @($empty) @("pid 7")
Test-Story "uma linha velha e uma nova: só a nova aparece" @($old, $new) @($new, "não pediu o endereço") @($old, $empty)
Test-Story "a Bridge pediu o endereço de novo depois da abertura" @($old, $new, $kick) @($new, $kick, "a Bridge pediu o endereço do app de novo (") @($old)
$kick2 = Get-Line 22 "A página do app ainda não começou a carregar; a janela pediu o endereço do app de novo (2º pedido de 3)."
$kick3 = Get-Line 32 "A página do app ainda não começou a carregar; a janela pediu o endereço do app de novo (3º pedido de 3)."
$gaveUp = Get-Line 42 "A página do app não começou a carregar nem depois de 3 pedidos do endereço; a janela diz que a Bridge não abriu a tela."
Test-Story "dois pedidos contam como dois" @($new, $kick, $kick2) @("a Bridge pediu o endereço do app de novo (2 vez(es)") @("o vigia desistiu")
Test-Story "o vigia desistiu depois de 3 pedidos" @($new, $kick, $kick2, $kick3, $gaveUp) @("o vigia desistiu depois de 3 pedido(s)", $gaveUp) @("a Bridge pediu o endereço do app de novo (")
Test-Story "o pedido de antes da abertura não conta" @($old, $new) @("não pediu o endereço") @("a Bridge pediu o endereço do app de novo (")
Test-Story "a hora da abertura em UTC dá o mesmo que em hora local" @($old, $new) @($new) @($old, $empty) $opened.ToUniversalTime()
Test-Story "uma linha sem hora no começo do log não conta" @("panicked at core/src/lib.rs", $new) @($new) @("panicked", $empty)
Test-Story "o bridge.log vazio" @() @($empty) @()
Remove-Item -LiteralPath $log -Force
if (-not (Get-PageStory $opened $log).Contains($empty)) {
  Write-Output "  - sem o bridge.log, a história devia dizer que não há linha."
  $failed++
}
$tail = @(1..40 | ForEach-Object { Get-Line (2 + $_) "linha $_" })
Test-Story "o fim do log são as 25 últimas linhas da abertura" $tail @("linha 40", "linha 16") @("linha 15")
Remove-Item -LiteralPath $folder -Recurse -Force

$frame = [System.Windows.Rect]::new(100, 100, 900, 700)
function Test-Seen([bool]$want, [string]$what, $offscreen, $box) {
  $got = Test-OnScreen $offscreen $box $frame
  if ($got -ne $want) {
    Write-Output "  - à vista devia dar '$want' e deu '$got': $what"
    $script:failed++
  }
}
Test-Seen $true "o botão da confirmação dentro da janela" $false ([System.Windows.Rect]::new(400, 300, 120, 32))
Test-Seen $true "um cartão que encosta na borda da janela" $false ([System.Windows.Rect]::new(100, 100, 900, 700))
Test-Seen $false "a UIA diz que está fora da tela" $true ([System.Windows.Rect]::new(400, 300, 120, 32))
Test-Seen $false "cortado embaixo, como a confirmação presa no cartão" $false ([System.Windows.Rect]::new(400, 760, 120, 80))
Test-Seen $false "fora à direita" $false ([System.Windows.Rect]::new(980, 300, 120, 32))
Test-Seen $false "sem tamanho" $false ([System.Windows.Rect]::new(400, 300, 0, 0))
Test-Seen $false "sem retângulo" $false ([System.Windows.Rect]::Empty)
Test-Seen $false "a UIA não respondeu se está fora da tela (elemento que sumiu no meio da leitura)" $null ([System.Windows.Rect]::new(400, 300, 120, 32))
Test-Seen $false "a UIA não deu o retângulo" $false $null

$panel = [System.Windows.Rect]::new(100, 160, 900, 580)
function Test-Clear([bool]$want, [string]$what, $box) {
  $got = Test-ClearOfFade $box $panel 24
  if ($got -ne $want) {
    Write-Output "  - fora do esmaecido devia dar '$want' e deu '$got': $what"
    $script:failed++
  }
}
Test-Clear $true "um tema no meio da grade" ([System.Windows.Rect]::new(200, 400, 160, 100))
Test-Clear $true "um tema que acaba onde o esmaecido de baixo começa" ([System.Windows.Rect]::new(200, 616, 160, 100))
Test-Clear $false "a última fileira por baixo do esmaecido, como no print da grade clara" ([System.Windows.Rect]::new(200, 640, 160, 100))
Test-Clear $false "um tema por baixo do esmaecido de cima" ([System.Windows.Rect]::new(200, 170, 160, 100))
Test-Clear $false "um tema fora da área que rola, sem retângulo" ([System.Windows.Rect]::Empty)
Test-Clear $false "a UIA não deu o retângulo" $null

if ($failed -gt 0) {
  Write-Output "test-page-wait: $failed caso(s) errado(s)."
  exit 1
}
Write-Output "test-page-wait: a espera da página lê só as linhas do bridge.log depois da própria abertura, em UTC, e diz quantas vezes a Bridge pediu o endereço de novo e se o vigia desistiu; nas folhas e confirmações, só vale o que está à vista (não fora da tela e inteiro dentro da janela), e nas grades de temas, só o que está fora do esmaecido."
