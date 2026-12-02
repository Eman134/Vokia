import { ref, watch, type WatchSource } from 'vue'
import { evaluatePromptQuality, type DecisionScore } from './decisionApi'

/**
 * Avalia continuamente a qualidade do prompt digitado com debounce,
 * expondo estado de carregamento e pontuação (0..4) do Vokia Decision.
 */
export function usePromptDecision(source: WatchSource<string>) {
  const thinking = ref(false)
  const result = ref<DecisionScore | null>(null)
  let timer: ReturnType<typeof setTimeout> | null = null

  watch(source, (val) => {
    if (timer) clearTimeout(timer)
    const trimmed = val.trim()
    if (trimmed.length < 4) {
      result.value = null
      thinking.value = false
      return
    }
    thinking.value = true
    timer = setTimeout(async () => {
      try {
        result.value = await evaluatePromptQuality(trimmed)
      } catch {
        result.value = null
      } finally {
        thinking.value = false
      }
    }, 320)
  })

  return { thinking, result }
}
