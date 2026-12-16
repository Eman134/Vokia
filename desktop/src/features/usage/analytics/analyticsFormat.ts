export const NO_VALUE = '—'
const THOUSAND = 1000

export function formatTokensPerSec(rate: number | null): string {
  if (rate === null || !Number.isFinite(rate) || rate <= 0) return NO_VALUE
  if (rate >= THOUSAND) return `${(rate / THOUSAND).toFixed(1)}k tok/s`
  return `${rate.toFixed(1)} tok/s`
}

export function formatSpeedup(ratio: number | null): string {
  if (ratio === null || !Number.isFinite(ratio) || ratio <= 0) return NO_VALUE
  if (ratio >= 100) return `${Math.round(ratio)}x`
  if (ratio >= 10) return `${ratio.toFixed(1)}x`
  return `${ratio.toFixed(2)}x`
}

export function formatPercent(value: number): string {
  return `${value.toFixed(1)}%`
}

// A data vem como dia civil (AAAA-MM-DD) do fuso da consulta: lida ao meio-dia UTC para não virar o dia ao formatar.
export function shortDateLabel(isoDate: string, locale: string): string {
  const date = new Date(`${isoDate}T12:00:00Z`)
  if (Number.isNaN(date.getTime())) return isoDate
  return new Intl.DateTimeFormat(locale, { day: '2-digit', month: '2-digit', timeZone: 'UTC' }).format(date)
}

export function isUnpriced(row: { unpricedTurns: number; costUsdEstimated: number | null }): boolean {
  return row.unpricedTurns > 0 && row.costUsdEstimated === null
}

// Razão entre o tempo humano estimado e o tempo real da IA; null sem as duas medidas.
export function speedupOf(humanMs: number, aiMs: number): number | null {
  return aiMs > 0 && humanMs > 0 ? humanMs / aiMs : null
}
