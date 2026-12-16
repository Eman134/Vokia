import { normalizeName } from '../../team/useRoster'
import type { SearchKind } from '../searchApi'
import { FILTER_CHIPS, type SearchFilterChip } from './paletteTypes'

const MARK_OPEN = '<mark>'
const MARK_CLOSE = '</mark>'

const BACKEND_KINDS: Record<SearchFilterChip, readonly SearchKind[]> = {
  actions: [],
  projects: ['projects'],
  agents: ['agents'],
  cards: ['cards'],
  artifacts: ['plans', 'artifacts'],
  memories: ['memories'],
  messages: ['messages'],
  all: ['projects', 'agents', 'cards', 'plans', 'artifacts', 'memories', 'messages'],
}

export function backendKindsForChip(chip: SearchFilterChip): readonly SearchKind[] {
  return BACKEND_KINDS[chip]
}

export function tokenize(text: string): string[] {
  return normalizeName(text)
    .split(/[^a-z0-9]+/)
    .filter(Boolean)
}

export function matchesTokens(haystack: string, tokens: readonly string[]): boolean {
  if (tokens.length === 0) return true
  const folded = normalizeName(haystack)
  return tokens.every((token) => folded.includes(token))
}

// Marca só o primeiro trecho achado; a comparação ignora acento, mas o recorte é no texto original.
export function highlightMatch(text: string, tokens: readonly string[]): string {
  if (tokens.length === 0 || text.trim() === '') return text
  const folded = normalizeName(text)
  let bestStart = -1
  let bestLen = 0
  for (const token of tokens) {
    const index = folded.indexOf(token)
    if (index !== -1 && (bestStart === -1 || index < bestStart)) {
      bestStart = index
      bestLen = token.length
    }
  }
  if (bestStart === -1) return text
  const chars = [...text]
  const end = Math.min(bestStart + bestLen, chars.length)
  return `${chars.slice(0, bestStart).join('')}${MARK_OPEN}${chars.slice(bestStart, end).join('')}${MARK_CLOSE}${chars.slice(end).join('')}`
}

// Os prefixos (>, @, #) vêm dos próprios chips, para a ajuda e o filtro não divergirem.
export function parseQueryPrefix(raw: string): { prefixChip: SearchFilterChip | null; term: string } {
  const trimmed = raw.trimStart()
  const chip = FILTER_CHIPS.find((option) => option.prefix && trimmed.startsWith(option.prefix))
  if (chip?.prefix) return { prefixChip: chip.id, term: trimmed.slice(chip.prefix.length).trim() }
  return { prefixChip: null, term: trimmed.trim() }
}
