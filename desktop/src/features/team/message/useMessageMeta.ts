import { computed, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { agentName } from '../agents'
import type { Speaker, VokiaMessage } from '../events'
import { formatMessageRef } from '../messageRef'
import { formatCostUsd, formatUsageModel, tokenSplit } from '../messageUsageFormat'
import { useRoster } from '../useRoster'
import { useUserProfile } from '../../profile/useUserProfile'
import { isBetweenAgents } from '../timeline'

const TIME_FORMAT_CACHE = new Map<string, Intl.DateTimeFormat>()

export function timeFormatterFor(locale: string): Intl.DateTimeFormat {
  let format = TIME_FORMAT_CACHE.get(locale)
  if (!format) {
    format = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' })
    TIME_FORMAT_CACHE.set(locale, format)
  }
  return format
}

// O que o cabeçalho de toda mensagem mostra: nomes, hora, referência e uso do modelo.
export function useMessageMeta(message: Ref<VokiaMessage>) {
  const { locale } = useI18n()
  const roster = useRoster()
  const userProfile = useUserProfile()
  const timeFormat = computed(() => timeFormatterFor(locale.value))
  const usage = computed(() => (message.value.from !== 'user' ? message.value.usage : undefined))

  function speakerName(speaker: Speaker): string {
    return speaker === 'user' ? userProfile.displayName : agentName(speaker)
  }

  return {
    timeFormat,
    usage,
    usageModel: computed(() => formatUsageModel(usage.value)),
    usageCost: computed(() => formatCostUsd(usage.value?.costUsd)),
    usageSplit: computed(() => tokenSplit(usage.value)),
    refId: computed(() => formatMessageRef(message.value.time)),
    role: computed(() => roster.profileOf(message.value.from)?.role),
    speakerName,
    author: computed(() => (isBetweenAgents(message.value) ? `${speakerName(message.value.from)} → ${speakerName(message.value.to)}` : speakerName(message.value.from))),
  }
}

export type MessageMeta = ReturnType<typeof useMessageMeta>
