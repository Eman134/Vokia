import { defineStore } from 'pinia'
import { ref } from 'vue'
import type { VokiaPrototypeChanged } from '../team/eventTypes/changeTypes'

// Por quanto tempo o cursor do agente fica na tela depois da última gravação dele.
const CURSOR_TTL_MS = 8000
// Gravações da própria tela ou do "desfazer" não são de um agente trabalhando.
const PASSIVE_AUTHORS = new Set(['user', 'undo'])
// A revisão chega por evento antes do documento novo: a montagem animada vale se o HTML mudar logo depois.
const PENDING_ASSEMBLY_TTL_MS = 20000

export interface PendingAssembly {
  author: string
  at: number
}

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
  const pendingAssemblies = new Map<string, PendingAssembly>()
  const lastAuthors = new Map<string, string>()

  const assemblyKey = (id: string, frameId: string | null): string => `${id}\u0000${frameId ?? ''}`

  function expire(id: string, author: string): void {
    cursors.value = { ...cursors.value, [id]: (cursors.value[id] ?? []).filter((cursor) => cursor.author !== author) }
    timers.delete(`${id}\u0000${author}`)
  }

  function onChanged(event: VokiaPrototypeChanged): void {
    const author = event.author
    if (!author || PASSIVE_AUTHORS.has(author)) return
    pendingAssemblies.set(assemblyKey(event.id, event.frameId ?? null), { author, at: Date.now() })
    lastAuthors.set(event.id, author)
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

  // Consome a revisão de agente que ainda não foi encenada neste frame (a gravação sem frame vale para o primeiro que mudar).
  function takeAssembly(id: string, frameId: string): PendingAssembly | null {
    for (const key of [assemblyKey(id, frameId), assemblyKey(id, null)]) {
      const entry = pendingAssemblies.get(key)
      if (!entry) continue
      pendingAssemblies.delete(key)
      if (Date.now() - entry.at <= PENDING_ASSEMBLY_TTL_MS) return entry
    }
    return null
  }

  function lastAuthorOf(id: string): string | null {
    return lastAuthors.get(id) ?? null
  }

  return { cursors, onChanged, cursorsOf, takeAssembly, lastAuthorOf }
})
