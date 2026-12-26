import type { TimelineItem } from '../timeline'

const MIN_ITEMS_FOR_RECAP = 4
const RECAP_MAX_CHARS = 160
const ELLIPSIS = '...'

export interface ThreadRecap {
  from: string
  text: string
}

function lastMessageOf(item: TimelineItem) {
  if (item.type === 'entry' && item.entry.type === 'message') return item.entry
  return item.type === 'group' ? item.messages.at(-1) : undefined
}

// Markdown e blocos de código viram texto corrido de uma linha, cortado no limite do resumo.
export function plainText(markdown: string): string {
  const clean = markdown
    .replace(/<!--[\s\S]*?-->/g, ' ')
    .replace(/```[\s\S]*?```/g, ' ')
    .replace(/[#>*_`]/g, '')
    .replace(/\s+/g, ' ')
    .trim()
  return clean.length > RECAP_MAX_CHARS ? `${clean.slice(0, RECAP_MAX_CHARS - ELLIPSIS.length)}${ELLIPSIS}` : clean
}

// Última fala de agente de uma thread já com conversa, para lembrar onde ela parou.
export function threadRecapOf(timeline: readonly TimelineItem[], nameOf: (agent: string) => string): ThreadRecap | null {
  if (timeline.length < MIN_ITEMS_FOR_RECAP) return null
  for (let index = timeline.length - 1; index >= 0; index -= 1) {
    const message = lastMessageOf(timeline[index])
    if (!message || message.from === 'user') continue
    const text = plainText(message.text)
    if (text) return { from: nameOf(message.from), text }
  }
  return null
}
