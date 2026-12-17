import { defineStore } from 'pinia'
import { ref } from 'vue'
import type { VokiaPrototypeChanged } from '../team/eventTypes/changeTypes'

// Por quanto tempo o cursor do agente fica na tela depois da última gravação dele.
const CURSOR_TTL_MS = 8000
// Gravações da própria tela ou do "desfazer" não são de um agente trabalhando.
const PASSIVE_AUTHORS = new Set(['user', 'undo'])

export interface AgentCursor {
  author: string
  frameId: string | null
  focus: string | null
  revision: number | null
  at: number
}

export const usePrototypeLive = defineStore('prototypeLive', () => {
  const cursors = ref<Record<string, AgentCursor[]>>({})
  const timers = new Map<string, ReturnType<typeof setTimeout>>()

  function expire(id: string, author: string): void {
    cursors.value = { ...cursors.value, [id]: (cursors.value[id] ?? []).filter((cursor) => cursor.author !== author) }
    timers.delete(`${id}\u0000${author}`)
  }

  function onChanged(event: VokiaPrototypeChanged): void {
    const author = event.author
    if (!author || PASSIVE_AUTHORS.has(author)) return
    const cursor: AgentCursor = { author, frameId: event.frameId ?? null, focus: event.focus ?? null, revision: event.revision ?? null, at: Date.now() }
    const others = (cursors.value[event.id] ?? []).filter((entry) => entry.author !== author)
    cursors.value = { ...cursors.value, [event.id]: [...others, cursor] }
    const key = `${event.id}\u0000${author}`
    const previous = timers.get(key)
    if (previous !== undefined) clearTimeout(previous)
    timers.set(key, setTimeout(() => expire(event.id, author), CURSOR_TTL_MS))
  }

  function cursorsOf(id: string): AgentCursor[] {
    return cursors.value[id] ?? []
  }

  return { cursors, onChanged, cursorsOf }
})
