import type { TimelineItem } from '../timeline'
import { messageKeyOf } from './messageKeys'

const COMBINING_MARKS = /\p{M}/gu

// Busca sem diferenciar caixa nem acento: "reuniao" acha "reunião".
export function normalizeForSearch(text: string): string {
  return text.normalize('NFD').replace(COMBINING_MARKS, '').toLowerCase()
}

// Chaves das mensagens da tela atual que contêm o termo, da mais antiga para a mais nova.
export function findMatchKeys(timeline: readonly TimelineItem[], query: string): string[] {
  const needle = normalizeForSearch(query.trim())
  if (needle === '') return []
  const keys: string[] = []
  for (const item of timeline) {
    const messages = item.type === 'group' ? item.messages : item.type === 'entry' ? [item.entry] : []
    for (const message of messages) {
      const key = messageKeyOf(message)
      if (key !== undefined && 'text' in message && normalizeForSearch(message.text).includes(needle)) keys.push(key)
    }
  }
  return keys
}
