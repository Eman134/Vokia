import type { Agent } from '../team/events'
import type { ItemPlanEntry } from './backlogApi'
import type { BacklogState } from './backlogTypes'

export interface LinkedPlan {
  id: string
  name: string
  meta: string
}

export interface ItemPlan {
  state: BacklogState
  proposal?: string
  plan?: LinkedPlan
  agent?: Agent
  error?: string
  cancelled?: boolean
  interim?: string
  // Proposta que este pedido vai substituir.
  replaced?: string
  // O turno do pedido terminou com uma pergunta ao usuário: o plano chega depois, em outro turno.
  asked?: boolean
}

export const EMPTY_PLAN: ItemPlan = { state: 'vazio' }

export function toItemPlan(entry: ItemPlanEntry): ItemPlan {
  return { state: entry.state, proposal: entry.proposal, plan: entry.plan, agent: entry.agent }
}

export function linkedPlansOf(entries: ItemPlanEntry[]): LinkedPlan[] {
  const byId = new Map<string, LinkedPlan>()
  entries.forEach((entry) => {
    if (entry.plan) byId.set(entry.plan.id, entry.plan)
  })
  return [...byId.values()]
}

// Item cancelado continua esperando a resposta do agente, que é descartada ao chegar.
export function isAwaiting(current: ItemPlan | undefined, agent?: Agent): boolean {
  return (
    current?.agent !== undefined &&
    (agent === undefined || current.agent === agent) &&
    (current.state === 'gerando' || current.cancelled === true)
  )
}

// Depois da pergunta ninguém mais avisa que o plano saiu: o que o agente gravou no card encerra a espera.
export function keepsAwaiting(current: ItemPlan, saved: ItemPlanEntry | undefined): boolean {
  if (current.cancelled === true) return true
  if (current.state !== 'gerando') return false
  return !(current.asked === true && saved !== undefined && saved.proposal !== current.replaced)
}
