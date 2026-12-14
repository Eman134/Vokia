import { ref } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from '../team/eventRegistry'
import { t } from '../../i18n'
import type { VokiaStepRouted } from '../team/events'
import type { ModelTier } from '../team/teamApi'
import { saveStepModel } from './routingApi'

function keyOf(projectId: number, itemId: string): string {
  return `${projectId}:${itemId}`
}

// Último roteamento de cada agente em cada card: o backend decide a cada turno e o evento é a fonte da verdade.
export const useStepRoutes = defineStore('step-routes', () => {
  const byCard = ref<Record<string, Record<string, VokiaStepRouted>>>({})
  const error = ref<string | null>(null)

  function routesOf(projectId: number, itemId: string): VokiaStepRouted[] {
    return Object.values(byCard.value[keyOf(projectId, itemId)] ?? {})
  }

  function routeFor(projectId: number, itemId: string, agent: string): VokiaStepRouted | undefined {
    return byCard.value[keyOf(projectId, itemId)]?.[agent]
  }

  function apply(event: VokiaStepRouted): void {
    if (event.itemId === null) return
    const key = keyOf(event.projectId, event.itemId)
    byCard.value[key] = { ...byCard.value[key], [event.agent]: event }
  }

  const isOverridden = (route: VokiaStepRouted): boolean => route.userChosen || route.reasons.includes('advisor')

  // Muda um eixo e mantém o outro como está na etapa; os dois vazios devolvem a etapa ao automático.
  async function setAgentOverride(
    projectId: number,
    itemId: string,
    agent: string,
    change: { tier?: ModelTier | null; effort?: string | null },
  ): Promise<void> {
    const existing = routeFor(projectId, itemId, agent)
    const current =
      existing && isOverridden(existing) ? { tier: existing.tier, effort: existing.effort } : { tier: null, effort: null }
    const next = { ...current, ...change }
    try {
      await saveStepModel(projectId, itemId, agent, next)
      const key = keyOf(projectId, itemId)
      const hasOverride = next.tier !== null || next.effort !== null
      const updated: VokiaStepRouted = existing
        ? { ...existing, tier: next.tier, effort: next.effort, userChosen: hasOverride }
        : {
            type: 'step-routed',
            projectId,
            itemId,
            agent,
            model: '',
            class: 'standard',
            tier: next.tier,
            effort: next.effort,
            reasons: [],
            userChosen: hasOverride,
          }
      byCard.value[key] = { ...byCard.value[key], [agent]: updated }
      error.value = null
    } catch (failure) {
      error.value = t('routing.saveError', { error: String(failure) })
    }
  }

  async function choose(route: VokiaStepRouted, change: { tier?: ModelTier | null; effort?: string | null }): Promise<void> {
    if (route.itemId === null) return
    await setAgentOverride(route.projectId, route.itemId, route.agent, change)
  }

  return { error, routesOf, routeFor, apply, choose, setAgentOverride, isOverridden }
})

export function registerStepRouteEvents(): void {
  onEvent('step-routed', (event) => useStepRoutes().apply(event))
}
