const RECENT_STORAGE_KEY = 'vokia:terminal-palette:recent'
const MAX_RECENTS = 5

function defaultStorage(): Storage | null {
  return typeof window !== 'undefined' ? window.localStorage : null
}

/**
 * Lê do armazenamento local a lista ordenada das últimas opções de terminal iniciadas.
 */
export function readRecentTerminalKeys(storage: Pick<Storage, 'getItem'> | null = defaultStorage()): string[] {
  if (!storage) return []
  try {
    const raw = storage.getItem(RECENT_STORAGE_KEY)
    if (!raw) return []
    const parsed = JSON.parse(raw)
    if (!Array.isArray(parsed)) return []
    return parsed
      .filter((item): item is string => typeof item === 'string' && item.trim() !== '')
      .slice(0, MAX_RECENTS)
  } catch {
    return []
  }
}

/**
 * Registra uma opção recém-iniciada no topo dos recentes, sem duplicatas e limitada ao máximo configurado.
 */
export function recordRecentTerminalKey(
  current: readonly string[],
  key: string,
  storage: Pick<Storage, 'setItem'> | null = defaultStorage(),
): string[] {
  const clean = key.trim()
  if (!clean) return [...current]
  const next = [clean, ...current.filter((item) => item !== clean)].slice(0, MAX_RECENTS)
  if (storage) {
    try {
      storage.setItem(RECENT_STORAGE_KEY, JSON.stringify(next))
    } catch {
      // ignora falha de persistência local
    }
  }
  return next
}

/**
 * Resolve as chaves recentes contra as opções disponíveis atualmente, preservando a ordem de uso.
 */
export function buildRecentTerminalOptions<T extends { key: string }>(
  allOptions: readonly T[],
  recentKeys: readonly string[],
  recentGroupLabel: string,
): (T & { renderKey: string; group: string })[] {
  if (recentKeys.length === 0) return []
  const byKey = new Map(allOptions.map((option) => [option.key, option]))
  const recents: (T & { renderKey: string; group: string })[] = []
  for (const key of recentKeys) {
    const match = byKey.get(key)
    if (!match) continue
    recents.push({
      ...match,
      renderKey: `recent:${match.key}`,
      group: recentGroupLabel,
    })
  }
  return recents
}
