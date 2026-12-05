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

  function apply(event: VokiaStepRouted): void {
    if (event.itemId === null) return
    const key = keyOf(event.projectId, event.itemId)
    byCard.value[key] = { ...byCard.value[key], [event.agent]: event }
  }

  const isOverridden = (route: VokiaStepRouted): boolean => route.userChosen || route.reasons.includes('advisor')

  // Muda um eixo e mantém o outro como está na etapa; os dois vazios devolvem a etapa ao automático.
  async function choose(route: VokiaStepRouted, change: { tier?: ModelTier | null; effort?: string | null }): Promise<void> {
    if (route.itemId === null) return
    const current = isOverridden(route) ? { tier: route.tier, effort: route.effort } : { tier: null, effort: null }
    const next = { ...current, ...change }
    try {
      await saveStepModel(route.projectId, route.itemId, route.agent, next)
      error.value = null
    } catch (failure) {
      error.value = t('routing.saveError', { error: String(failure) })
    }
  }

  return { error, routesOf, apply, choose, isOverridden }
})

export function registerStepRouteEvents(): void {
  onEvent('step-routed', (event) => useStepRoutes().apply(event))
}
