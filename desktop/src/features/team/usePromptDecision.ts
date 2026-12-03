import { ref, watch, type WatchSource } from 'vue'
import {
  evaluatePromptQuality,
  routeMessageDecision,
  type DecisionScore,
  type RoutingCandidate,
  type RoutingDecision,
} from './decisionApi'

/**
 * Avalia continuamente a qualidade do prompt digitado e sugere auto-roteamento
 * via Vokia Decision com debounce.
 */
export function usePromptDecision(
  source: WatchSource<string>,
  candidates?: () => readonly RoutingCandidate[],
) {
  const thinking = ref(false)
  const result = ref<DecisionScore | null>(null)
  const routing = ref<RoutingDecision | null>(null)
  let timer: ReturnType<typeof setTimeout> | null = null

  watch(source, (val) => {
    if (timer) clearTimeout(timer)
    const trimmed = val.trim()
    if (trimmed.length < 4) {
      result.value = null
      routing.value = null
      thinking.value = false
      return
    }
    thinking.value = true
    timer = setTimeout(async () => {
      try {
        const list = candidates?.() ?? []
        const [score, route] = await Promise.all([
          evaluatePromptQuality(trimmed),
          list.length > 0 ? routeMessageDecision(trimmed, list) : Promise.resolve(null),
        ])
        result.value = score
        routing.value = route
      } catch {
        result.value = null
        routing.value = null
      } finally {
        thinking.value = false
      }
    }, 320)
  })

  return { thinking, result, routing }
}
