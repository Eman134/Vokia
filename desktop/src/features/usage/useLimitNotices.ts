import { ref, watch, type WatchStopHandle } from 'vue'
import { defineStore } from 'pinia'
import { useBalloons } from '../balloon/useBalloons'
import { useActiveLlm } from '../providers/useActiveLlm'
import { useUsage } from './useUsage'
import { isUsageOfCli, providerShortName, windowKindLabel } from './usagePlans'
import {
  LIMIT_LEVELS,
  buildLimitBalloon,
  levelOf,
  type LimitContext,
  type LimitLevel,
  type LimitNoticeKind,
} from './limitNotices'

export const useLimitNotices = defineStore('limitNotices', () => {
  const usage = useUsage()
  const balloons = useBalloons()
  const lastLevel = ref<LimitLevel>('none')
  const activeLlm = useActiveLlm()
  let warnBalloonId: string | null = null
  let pauseNoticeShown = false
  let stopWatch: WatchStopHandle | null = null

  function rankOf(level: LimitLevel): number {
    return LIMIT_LEVELS.indexOf(level)
  }

  function show(kind: LimitNoticeKind, context: LimitContext): void {
    const item = buildLimitBalloon(kind, context)
    if (kind === 'warn75') {
      warnBalloonId = item.id
    }
    const replaced =
      kind === 'pause90' && warnBalloonId !== null && balloons.replace(warnBalloonId, item)
    if (!replaced) {
      balloons.enqueue(item)
    }
  }

  async function hasFallbackChain(): Promise<boolean> {
    if (!activeLlm.loaded) {
      await activeLlm.load()
    }
    return activeLlm.fallback.enabled && activeLlm.fallback.chain.length > 0
  }

  async function onFiveHourChange(percent: number | null): Promise<void> {
    const critical = usage.mostCritical
    // Sem leitura do provedor dos agentes, o mais crítico é de outro, que não pausa ninguém.
    if (critical === null || !isUsageOfCli(critical.provider.providerId, activeLlm.active.cli)) {
      return
    }
    const previous = lastLevel.value
    const next = levelOf(percent)
    lastLevel.value = next
    const context: LimitContext = {
      provider: providerShortName(critical.provider),
      window: windowKindLabel(critical.window.kind, critical.window.label),
      percent: percent ?? 0,
      resetsAt: critical.window.resetsAt,
      nowMs: usage.now,
    }
    if (previous === 'pause90' && next !== 'pause90') {
      if (pauseNoticeShown) {
        pauseNoticeShown = false
        show('renewed', context)
      }
      return
    }
    if (rankOf(next) > rankOf(previous) && next !== 'none') {
      if (next === 'pause90') {
        // Com fallback configurado os agentes continuam sozinhos, então não há pausa a avisar.
        if (await hasFallbackChain()) {
          return
        }
        pauseNoticeShown = true
      }
      show(next, context)
    }
  }

  function start(): void {
    if (stopWatch !== null) {
      return
    }
    stopWatch = watch([() => usage.fiveHour, () => activeLlm.active.cli], ([percent]) => onFiveHourChange(percent))
  }

  function stop(): void {
    stopWatch?.()
    stopWatch = null
  }

  return { start, stop }
})
