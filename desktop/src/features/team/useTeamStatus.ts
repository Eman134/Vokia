import { computed, onScopeDispose, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { useDecisions } from '../decisions/useDecisions'
import { useAgentControl } from '../panel/useAgentControl'
import { useUsage } from '../usage/useUsage'
import { useUsageLimit } from '../usage/useUsageLimit'
import { usageLimitText } from '../usage/usageLimitCopy'
import { useFeed } from './useFeed'
import { useRoster } from './useRoster'
import { useBacklog } from '../backlog/useBacklog'
import { useEphemeral } from '../workHub/ephemeral/useEphemeral'
import type { AgentProfile } from './teamApi'
import { activeToolSummary } from './activitySummary'
import {
  DONE_HOLD_MS,
  errorCopy,
  needsYouCopy,
  resolveTeamStatus,
  STATUS_COPY,
  STATUS_RING,
  type TeamStatus,
  workingCopy,
} from './status'

const DONE_TICK_MS = 1000
const ERROR_HOLD_MS = 10_000

export const useTeamStatus = defineStore('teamStatus', () => {
  const feed = useFeed()
  const roster = useRoster()
  const backlog = useBacklog()
  const ephemeral = useEphemeral()
  const control = useAgentControl()
  const usage = useUsage()
  const usageLimit = useUsageLimit()
  const decisions = useDecisions()
  const now = ref(Date.now())
  const doneUntil = ref(0)
  const errorUntil = ref(0)
  let doneTimer: ReturnType<typeof setInterval> | null = null
  let errorTimer: ReturnType<typeof setTimeout> | null = null

  // Mensagens do usuário também entram no feed; só erro ou resposta de agente mudam o estado.
  const outcomes = computed(() =>
    feed.feed.filter((entry) => entry.type === 'error' || (entry.type === 'message' && entry.from !== 'user')),
  )
  const lastOutcome = computed(() => outcomes.value.at(-1))
  const lastIsError = computed(() => lastOutcome.value?.type === 'error' && now.value < errorUntil.value)

  watch(lastOutcome, (next) => {
    if (errorTimer !== null) {
      clearTimeout(errorTimer)
      errorTimer = null
    }
    if (next?.type === 'error') {
      now.value = Date.now()
      errorUntil.value = now.value + ERROR_HOLD_MS
      errorTimer = setTimeout(() => {
        now.value = Date.now()
        errorTimer = null
      }, ERROR_HOLD_MS)
    } else {
      errorUntil.value = 0
    }
  })

  onScopeDispose(() => {
    if (errorTimer !== null) clearTimeout(errorTimer)
  })
  const allAgentsPaused = computed(
    () => roster.agents.length > 0 && roster.agents.every((agent) => control.isPaused(agent.id)),
  )

  const activeEphemeralTurns = computed(() => Object.values(ephemeral.pendingByRoom))
  const combinedActiveAgents = computed<AgentProfile[]>(() => {
    const out: AgentProfile[] = [...feed.activeAgents]
    const seen = new Set(out.map((agent) => agent.id))
    for (const turn of activeEphemeralTurns.value) {
      if (seen.has(turn.targetAgentId)) continue
      seen.add(turn.targetAgentId)
      const known = roster.profileOf(turn.targetAgentId)
      out.push(
        known ?? ({
          id: turn.targetAgentId,
          name: turn.targetAgentName || turn.targetAgentId,
        } as AgentProfile),
      )
    }
    return out
  })

  const status = computed<TeamStatus>(() =>
    resolveTeamStatus({
      fiveHour: usage.fiveHour,
      allPaused: allAgentsPaused.value,
      lastIsError: lastIsError.value,
      pendingDecisions: decisions.pendingCount,
      activeAgents: combinedActiveAgents.value,
      doneUntil: doneUntil.value,
      now: now.value,
    }),
  )
  function activeStepFor(agentId: Parameters<typeof feed.stepLabelOf>[0]): string | undefined {
    if (feed.stateOf(agentId) === 'waiting') {
      return feed.waitingLabel(agentId) ?? feed.stepLabelOf(agentId)
    }
    const tool = activeToolSummary(
      feed.liveActivityOf(agentId),
      (id) => backlog.items.find((item) => item.id === id)?.title,
      (id) => roster.nameOf(id),
    )
    return tool?.label ?? feed.stepLabelOf(agentId)
  }

  const copy = computed(() => {
    if (status.value === 'working') {
      const running = feed.activeAgents.filter((agent) => {
        const state = feed.stateOf(agent.id)
        return state === 'thinking' || state === 'sending'
      })
      const ephemeralStep = activeEphemeralTurns.value
        .map((turn) => {
          const tool = activeToolSummary(
            turn.activity,
            (id) => backlog.items.find((item) => item.id === id)?.title,
            (id) => roster.nameOf(id),
          )
          return tool?.label ?? turn.activity?.currentStepLabel?.trim()
        })
        .find((label): label is string => Boolean(label))
      const stepLabel =
        running.map((agent) => activeStepFor(agent.id)).find((label): label is string => label !== undefined) ??
        feed.activeAgents
          .map((agent) => activeStepFor(agent.id) ?? feed.waitingLabel(agent.id))
          .find((label): label is string => label !== undefined) ??
        ephemeralStep
      return workingCopy(combinedActiveAgents.value, stepLabel)
    }
    if (status.value === 'error') {
      const last = lastOutcome.value
      return errorCopy(last?.type === 'error' ? last.message : '')
    }
    return status.value === 'needs-you' ? needsYouCopy() : STATUS_COPY[status.value]
  })
  const limitExhausted = computed(() => status.value !== 'working' && usageLimit.visible && usageLimit.notice !== null)
  const ring = computed(() => (limitExhausted.value ? 'stroke-warn' : STATUS_RING[status.value]))
  const statusText = computed(() => {
    if (limitExhausted.value && usageLimit.notice !== null) {
      return usageLimitText(usageLimit.notice, usage.now)
    }
    return [copy.value.status, copy.value.detail].filter(Boolean).join(' · ')
  })
  const placeholder = computed(() => copy.value.placeholder)

  function stopDoneTimer(): void {
    if (doneTimer !== null) {
      clearInterval(doneTimer)
      doneTimer = null
    }
  }

  function tickDone(): void {
    now.value = Date.now()
    if (now.value >= doneUntil.value) {
      stopDoneTimer()
    }
  }

  function startDone(): void {
    stopDoneTimer()
    now.value = Date.now()
    doneUntil.value = now.value + DONE_HOLD_MS
    doneTimer = setInterval(tickDone, DONE_TICK_MS)
  }

  function lastIsAgentReply(): boolean {
    const last = feed.feed.at(-1)
    return last?.type === 'message' && last.to === 'user' && !last.isError && last.text !== 'Limite esgotado'
  }

  watch(
    () => feed.activeAgents.length,
    (count, previous) => {
      if (count > 0 && previous === 0) {
        stopDoneTimer()
        doneUntil.value = 0
      } else if (count === 0 && previous > 0 && lastIsAgentReply()) {
        startDone()
      }
    },
  )

  watch(status, (current) => {
    if (current !== 'done') {
      stopDoneTimer()
      doneUntil.value = 0
    }
  })

  onScopeDispose(stopDoneTimer)

  return { status, ring, limitExhausted, statusText, placeholder }
})
