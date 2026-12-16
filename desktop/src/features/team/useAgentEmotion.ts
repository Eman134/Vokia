import { computed, onScopeDispose, ref, toValue, watch, type ComputedRef, type MaybeRefOrGetter } from 'vue'
import { useDecisions } from '../decisions/useDecisions'
import { useAgentControl } from '../panel/useAgentControl'
import { useUsageLimit } from '../usage/useUsageLimit'
import { resolveAgentEmotion, type AgentEmotion } from './agentEmotion'
import type { AgentState } from './events'
import { useFeed } from './useFeed'
import { USAGE_LIMIT_SENTINEL } from '../usage/usageLimitSentinel'

const CELEBRATION_DURATION_MS = 4000
const ERROR_DURATION_MS = 30_000

function isWorkingState(state: AgentState): boolean {
  return state === 'thinking' || state === 'sending'
}

export function useAgentEmotion(who: MaybeRefOrGetter<string>): ComputedRef<AgentEmotion> {
  const feed = useFeed()
  const agentControl = useAgentControl()
  const decisions = useDecisions()
  const usageLimit = useUsageLimit()

  const justFinished = ref(false)
  const recentError = ref(false)

  let celebrationTimer: ReturnType<typeof setTimeout> | null = null
  let errorTimer: ReturnType<typeof setTimeout> | null = null

  function clearCelebrationTimer(): void {
    if (celebrationTimer !== null) {
      clearTimeout(celebrationTimer)
      celebrationTimer = null
    }
  }

  function clearErrorTimer(): void {
    if (errorTimer !== null) {
      clearTimeout(errorTimer)
      errorTimer = null
    }
  }

  onScopeDispose(() => {
    clearCelebrationTimer()
    clearErrorTimer()
  })

  const agentId = computed(() => toValue(who))
  const state = computed(() => feed.stateOf(agentId.value))
  const paused = computed(() => agentControl.isPaused(agentId.value))
  const needsUser = computed(() => decisions.cards.some((card) => card.agent === agentId.value))

  const latestAgentMessage = computed(() => {
    const target = agentId.value
    for (let index = feed.feed.length - 1; index >= 0; index--) {
      const entry = feed.feed[index]
      if (entry.type === 'message' && entry.from === target) return entry
    }
    return undefined
  })

  watch(
    latestAgentMessage,
    (message) => {
      clearErrorTimer()
      if (!message || (!message.isError && message.text !== USAGE_LIMIT_SENTINEL)) {
        recentError.value = false
        return
      }
      const remainingMs = ERROR_DURATION_MS - (Date.now() - message.time)
      if (remainingMs <= 0) {
        recentError.value = false
        return
      }
      recentError.value = true
      errorTimer = setTimeout(() => {
        recentError.value = false
        errorTimer = null
      }, remainingMs)
    },
    { immediate: true },
  )

  const hasError = computed(
    () =>
      (usageLimit.visible && usageLimit.notice?.agent === agentId.value) ||
      (recentError.value && state.value === 'idle'),
  )

  watch(
    [agentId, state],
    ([nextAgent, nextState], [prevAgent, prevState]) => {
      if (nextAgent !== prevAgent) {
        clearCelebrationTimer()
        justFinished.value = false
        return
      }
      if (isWorkingState(nextState)) {
        clearCelebrationTimer()
        justFinished.value = false
        return
      }
      if (prevState !== undefined && isWorkingState(prevState) && nextState === 'idle' && !hasError.value && !paused.value) {
        clearCelebrationTimer()
        justFinished.value = true
        celebrationTimer = setTimeout(() => {
          justFinished.value = false
          celebrationTimer = null
        }, CELEBRATION_DURATION_MS)
      }
    },
  )

  return computed(() =>
    resolveAgentEmotion({
      paused: paused.value,
      hasError: hasError.value,
      needsUser: needsUser.value,
      state: state.value,
      justFinished: justFinished.value,
    }),
  )
}
