import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from '../team/eventRegistry'
import { t } from '../../i18n'
import type { BalloonItem } from '../balloon/balloonTypes'
import { useBalloons } from '../balloon/useBalloons'
import type {
  VokiaModelUnavailable,
  VokiaProviderDisabled,
  VokiaUsageLimit,
} from '../team/events'
import { availableProviders, resumeInterruptedRun, type AgentProfile, type CliPreset } from '../team/teamApi'
import { useFeed } from '../team/useFeed'
import { useRoster } from '../team/useRoster'
import { useActiveLlm } from '../providers/useActiveLlm'
import { useProviders } from '../providers/useProviders'
import { useUsage } from './useUsage'
import { MS_PER_SECOND, resetCountdownLabel } from './usagePlans'

const MIGRATION_PRIORITY = ['codex', 'antigravity', 'opencode', 'claude']

export const useUsageLimit = defineStore('usageLimit', () => {
  const usage = useUsage()
  const feed = useFeed()
  const roster = useRoster()
  const balloons = useBalloons()
  const notice = ref<VokiaUsageLimit | null>(null)
  const visible = computed(
    () =>
      notice.value !== null &&
      (notice.value.resetsAt === 0 || usage.now < notice.value.resetsAt * MS_PER_SECOND),
  )
  const resumable = computed(() => notice.value?.runId != null)

  function enqueueOrReplace(item: BalloonItem): void {
    if (!balloons.replace(item.id, item)) {
      balloons.enqueue(item)
    }
  }

  function pickAlternativeProvider(
    currentCli: string,
    installed: readonly string[],
    profileFallback: readonly { cli: string }[] = [],
  ): CliPreset | undefined {
    const activeLlm = useActiveLlm()
    const profileChain = profileFallback
      .map((item) => item.cli)
      .filter((id) => id !== currentCli && installed.includes(id))
    const globalChain = activeLlm.fallback.enabled
      ? activeLlm.fallback.chain
          .map((item) => item.cli)
          .filter((id) => id !== currentCli && installed.includes(id))
      : []
    const ordered = [
      ...profileChain,
      ...globalChain,
      ...MIGRATION_PRIORITY.filter((id) => id !== currentCli && installed.includes(id)),
      ...installed.filter((id) => id !== currentCli && !MIGRATION_PRIORITY.includes(id)),
    ]
    for (const id of ordered) {
      const preset = roster.presets.find((item) => item.id === id)
      if (preset !== undefined) {
        return preset
      }
    }
    return undefined
  }

  function resolveTargetModel(profile: AgentProfile, target: CliPreset): string {
    return (profile.modelTier ? target.tiers[profile.modelTier] : '') || target.defaultModel
  }

  async function migrateToProvider(
    profile: AgentProfile,
    target: CliPreset,
    resetsAt = 0,
  ): Promise<void> {
    const resolvedModel = resolveTargetModel(profile, target)
    const expiresInMs =
      resetsAt > 0 ? Math.max(60_000, resetsAt * MS_PER_SECOND - Date.now()) : null
    await useActiveLlm().applyOverride({
      agent: profile.id,
      cli: target.id,
      modelTier: profile.modelTier ?? null,
      model: resolvedModel,
      reason: 'usage-limit',
      expiresInMs,
    })
  }

  async function alternativeProviderFor(agent: string): Promise<CliPreset | undefined> {
    const profile = roster.profileOf(agent)
    if (profile === undefined || profile.builtin) {
      return undefined
    }
    const installed = await availableProviders().catch(() => [] as string[])
    return pickAlternativeProvider(profile.cli, installed, profile.fallback)
  }

  async function migrateAndContinue(
    profile: AgentProfile,
    target: CliPreset,
    runId: number | null,
    resetsAt: number,
  ): Promise<string | void> {
    try {
      await migrateToProvider(profile, target, resetsAt)
      if (runId !== null) {
        await resume(runId)
      }
      return t('usage.limit.continuingWith', { label: target.label })
    } catch (error) {
      feed.feed.push({ type: 'error', message: String(error) })
    }
  }

  async function suggestMigration(event: VokiaUsageLimit): Promise<void> {
    const balloonId = `limit-exhausted:${event.agent}`
    const profile = roster.profileOf(event.agent)
    const when = event.resetsAt > 0 ? resetCountdownLabel(event.resetsAt, usage.now) : null
    if (profile === undefined || profile.builtin) {
      if (when !== null) {
        enqueueOrReplace({
          id: balloonId,
          kind: 'limit',
          source: 'uso do plano',
          title: t('usage.limit.exhaustedTitle'),
          text: t('usage.limit.resetsWhen', { when }),
          mascot: 'pausado',
          actions: [{ id: 'wait', label: t('usage.notice.wait'), primary: true }],
        })
      }
      return
    }
    const installed = await availableProviders().catch(() => [] as string[])
    const target = pickAlternativeProvider(profile.cli, installed, profile.fallback)
    if (target === undefined) {
      if (when !== null) {
        enqueueOrReplace({
          id: balloonId,
          kind: 'limit',
          source: 'uso do plano',
          title: t('usage.limit.exhaustedTitle'),
          text: t('usage.limit.resetsWhen', { when }),
          mascot: 'pausado',
          actions: [{ id: 'wait', label: t('usage.notice.wait'), primary: true }],
        })
      }
      return
    }
    const model = resolveTargetModel(profile, target)
    const text =
      when !== null
        ? t('usage.limit.migratePromptWithWhen', {
            when,
            agent: profile.name,
            provider: target.label,
            model,
          })
        : t('usage.limit.migratePrompt', {
            agent: profile.name,
            provider: target.label,
            model,
          })
    enqueueOrReplace({
      id: balloonId,
      kind: 'limit',
      source: 'uso do plano',
      title: t('usage.limit.exhaustedTitle'),
      text,
      mascot: 'pausado',
      actions: [
        {
          id: 'migrate',
          label: t('usage.limit.continuingWith', { label: target.label }),
          primary: true,
          run: () => migrateAndContinue(profile, target, event.runId, event.resetsAt),
        },
        { id: 'wait', label: t('usage.notice.wait') },
      ],
    })
  }

  function suggestModelUnavailable(event: VokiaModelUnavailable): void {
    const profile = roster.profileOf(event.agent)
    const preset = roster.presets.find((item) => item.id === event.provider)
    const fallbackModel =
      preset?.models.find((m) => m !== event.model) ??
      preset?.tiers.intermediate ??
      preset?.defaultModel ??
      null

    const actions: BalloonItem['actions'] = []
    if (profile && preset && fallbackModel && fallbackModel !== event.model) {
      actions.push({
        id: 'use-available-model',
        label: t('usage.limit.useAvailableModel'),
        primary: true,
        run: async () => {
          await useActiveLlm().applyOverride({
            agent: profile.id,
            cli: preset.id,
            modelTier: null,
            model: fallbackModel,
            reason: 'model-unavailable',
          })
          return t('usage.limit.usingTempModel', { model: fallbackModel })
        },
      })
    }
    actions.push({
      id: 'open-setup',
      label: t('usage.limit.openSetup'),
      run: () => {
        useProviders().openSetup(event.provider)
      },
    })

    enqueueOrReplace({
      id: `model-unavailable:${event.agent}`,
      kind: 'limit',
      source: 'uso do plano',
      title: t('usage.limit.modelUnavailableTitle'),
      text: t('usage.limit.modelUnavailableText', {
        provider: event.provider,
        model: event.model,
        detail: event.detail,
      }),
      mascot: 'pausado',
      actions,
    })
  }

  function notifyProviderDisabled(event: VokiaProviderDisabled): void {
    enqueueOrReplace({
      id: `provider-disabled:${event.provider}`,
      kind: 'limit',
      source: 'uso do plano',
      title: t('usage.limit.providerDisabledTitle', { label: event.label }),
      text: t('usage.limit.providerDisabledText', { label: event.label, reason: event.reason }),
      mascot: 'pausado',
      actions: [
        {
          id: 'open-provider-setup',
          label: t('usage.limit.configureProviders'),
          primary: true,
          run: () => {
            useProviders().openSetup(event.provider)
          },
        },
      ],
    })
  }

  function apply(event: VokiaUsageLimit): void {
    usage.refreshClock()
    notice.value = event
    void suggestMigration(event)
  }

  function suggestFromLimitMessage(agent: string): void {
    if (notice.value?.agent === agent && visible.value) {
      return
    }
    const event: VokiaUsageLimit = {
      type: 'usage-limit',
      agent,
      projectId: 0,
      window: 'five-hour',
      resetsAt: 0,
      runId: null,
    }
    notice.value = event
    void suggestMigration(event)
  }

  async function resume(targetRunId?: number | null): Promise<void> {
    const runId = targetRunId ?? notice.value?.runId
    if (runId === null || runId === undefined) {
      return
    }
    notice.value = null
    try {
      await resumeInterruptedRun(runId)
    } catch (error) {
      feed.feed.push({ type: 'error', message: String(error) })
    }
  }

  return {
    notice,
    visible,
    resumable,
    apply,
    suggestFromLimitMessage,
    suggestModelUnavailable,
    notifyProviderDisabled,
    alternativeProviderFor,
    migrateToProvider,
    resume,
  }
})

export function registerUsageLimitEvents(): void {
  onEvent('usage-limit', (event) => useUsageLimit().apply(event))
  onEvent('model-unavailable', (event) => useUsageLimit().suggestModelUnavailable(event))
  onEvent('provider-disabled', (event) => useUsageLimit().notifyProviderDisabled(event))
  onEvent('message', (event) => {
    if (event.isError && event.from !== 'user' && event.text === 'Limite esgotado') {
      useUsageLimit().suggestFromLimitMessage(event.from)
    }
  })
}
