$ErrorActionPreference = "Stop"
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

if ($failed -gt 0) {
  Write-Output "test-page-wait: $failed caso(s) errado(s)."
  exit 1
}
Write-Output "test-page-wait: a espera da página lê só as linhas do bridge.log depois da própria abertura, em UTC, e diz quantas vezes a Bridge pediu o endereço de novo e se o vigia desistiu."
