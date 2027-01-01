$script:invariant = [System.Globalization.CultureInfo]::InvariantCulture

function Read-Ruler([string]$Path) {
  if (-not (Test-Path -LiteralPath $Path)) { throw "não achei a régua em $Path." }
  $ruler = Get-Content -LiteralPath $Path -Raw -Encoding UTF8 | ConvertFrom-Json
  if ("$($ruler.sha)" -notmatch '^[0-9a-f]{40}$') { throw "a régua ($Path) precisa do sha completo do main medido, e diz '$($ruler.sha)'." }
  if ($null -eq $ruler.fator -or [double]$ruler.fator -le 1) { throw "a régua ($Path) precisa de um fator acima de 1, e diz '$($ruler.fator)'." }
  foreach ($key in "0", "5", "bandeja", "anfitriao", "anfitriaoSemServidor") {
    $weight = $ruler.pesagem.PSObject.Properties[$key]
    if ($null -eq $weight -or $null -eq $weight.Value.picoMB -or [double]$weight.Value.picoMB -le 0) {
      throw "a régua ($Path) precisa do pico de memória da demonstração '$key' (pesagem.`"$key`".picoMB)."
    }
  }
  if ($null -eq $ruler.tamanho) { throw "a régua ($Path) precisa do tamanho (instaladorBytes e pastaInstaladaBytes)." }
  return $ruler
}

function Get-RulerCap([double]$Base, [double]$Factor, [double]$Current) {
  $cap = $Base * $Factor
  if ($Current -gt 0 -and $Current -lt $cap) { return $Current }
  return $cap
}

function Format-Number([double]$Value) {
  return $Value.ToString("0.##", $script:invariant)
}

function Format-Over([string]$What, [double]$Got, [double]$Cap, [string]$Unit) {
  $diff = $Got - $Cap
  $percent = if ($Cap -gt 0) { ($diff / $Cap * 100).ToString("0", $script:invariant) } else { "?" }
  $space = if ($Unit -eq "%") { "" } else { " " }
  return "  passou do teto: $What, $(Format-Number $Got)$space$Unit, está $(Format-Number $diff)$space$Unit acima dos $(Format-Number $Cap)$space$Unit ($percent% a mais)."
}
