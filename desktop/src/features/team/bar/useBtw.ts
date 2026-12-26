import { reactive } from 'vue'
import { askBtw } from '../teamApi'

export interface BtwSession {
  id: number
  agent: string
  question: string
  status: 'thinking' | 'done' | 'error'
  answer?: string
  error?: string
}

export const GLOBAL_BTW_SCOPE = 'global'
const DEFAULT_AGENT = 'ember'

const state = reactive<{ sessions: Record<string, BtwSession>; nextId: number }>({
  sessions: {},
  nextId: 1,
})

export interface BtwAsk {
  projectId: number | null
  agent: string | null
  question: string
  itemId?: string | null
  scope?: string
}

export function useBtw() {
  async function ask(args: BtwAsk): Promise<void> {
    const scope = args.scope ?? args.itemId ?? GLOBAL_BTW_SCOPE
    const id = state.nextId++
    const targetAgent = args.agent ?? DEFAULT_AGENT
    const base = { id, question: args.question }
    state.sessions[scope] = { ...base, agent: targetAgent, status: 'thinking' }
    try {
      const res = await askBtw(args)
      if (state.sessions[scope]?.id !== id) return
      state.sessions[scope] = { ...base, agent: res.agent, status: 'done', answer: res.answer }
    } catch (err) {
      if (state.sessions[scope]?.id !== id) return
      state.sessions[scope] = {
        ...base,
        agent: targetAgent,
        status: 'error',
        error: err instanceof Error ? err.message : String(err),
      }
    }
  }

  function session(scope: string = GLOBAL_BTW_SCOPE): BtwSession | null {
    return state.sessions[scope] ?? null
  }

  function dismiss(scope: string = GLOBAL_BTW_SCOPE): void {
    delete state.sessions[scope]
  }

  return {
    ask,
    session,
    dismiss,
  }
}
