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

  async function chooseTier(route: VokiaStepRouted, tier: ModelTier | null): Promise<void> {
    if (route.itemId === null) return
    try {
      await saveStepModel(route.projectId, route.itemId, route.agent, tier)
      error.value = null
    } catch (failure) {
      error.value = t('routing.saveError', { error: String(failure) })
    }
  }

  return { error, routesOf, apply, chooseTier }
})

export function registerStepRouteEvents(): void {
  onEvent('step-routed', (event) => useStepRoutes().apply(event))
}
