const SECONDS_LIMIT = 1e12

export function startOfDay(ms: number): number {
  return new Date(ms).setHours(0, 0, 0, 0)
}

// As threads guardam a hora em segundos ou em milissegundos, conforme a origem.
export function toMs(time: number): number {
  return time < SECONDS_LIMIT ? time * 1000 : time
}

// Primeiro item de cada dia -> início do dia. Item sem hora, ou fora de ordem, segue no dia anterior a ele.
export function dayBreaks<T, K>(items: readonly T[], keyOf: (item: T) => K, timeOf: (item: T) => number | undefined): Map<K, number> {
  const breaks = new Map<K, number>()
  let current = Number.NEGATIVE_INFINITY
  for (const item of items) {
    const time = timeOf(item)
    if (!time) continue
    const day = startOfDay(time)
    if (day <= current) continue
    current = day
    breaks.set(keyOf(item), day)
  }
  return breaks
}

export function dayLabel(day: number, now: number, locale: string, t: (key: string) => string): string {
  const today = new Date(startOfDay(now))
  if (day === today.getTime()) return t('team.day.today')
  if (day === new Date(today.getFullYear(), today.getMonth(), today.getDate() - 1).getTime()) return t('team.day.yesterday')
  const year = new Date(day).getFullYear() === today.getFullYear() ? undefined : 'numeric'
  return new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long', year }).format(day)
}
