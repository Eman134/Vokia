<script setup lang="ts">
import { computed, type Component } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, Clock, MessageCircleQuestion, Phone, TriangleAlert } from 'lucide-vue-next'
import { outcomeOf } from '../bar/voiceCall/callOutcome'
import { useCallReplies, type ReplyScope } from '../bar/voiceCall/callReplies'
import MarkdownText from '../MarkdownText.vue'
import { HAND_DRAWN_RADIUS } from '../../../ui/handDrawn'
import type { CallRecap, CallRecapRequest, CallRequestStatus } from './callRecapBlock'

const props = defineProps<{ recap: CallRecap; scope: ReplyScope }>()

const MS_PER_SECOND = 1000
const SECONDS_PER_MINUTE = 60
const STATUS_ICONS: Record<CallRequestStatus, { icon: Component; tone: string }> = {
  done: { icon: Check, tone: 'text-ok' },
  waiting: { icon: MessageCircleQuestion, tone: 'text-warn-text' },
  running: { icon: Clock, tone: 'text-warn-text' },
  failed: { icon: TriangleAlert, tone: 'text-danger' },
}

const { t } = useI18n()
const { repliesBetween } = useCallReplies()

// O recap sai ao desligar: o que ainda andava é completado pela resposta que chegar depois.
function current(request: CallRecapRequest): CallRecapRequest {
  if (request.status !== 'running') return request
  return { ...request, ...outcomeOf(repliesBetween(props.scope, request.sentAt)) }
}

const requests = computed(() => props.recap.requests.map(current))
const summary = computed(() => {
  const seconds = Math.max(1, Math.round((props.recap.endedAt - props.recap.startedAt) / MS_PER_SECOND))
  const duration =
    seconds < SECONDS_PER_MINUTE
      ? t('voiceCall.recap.seconds', { count: seconds })
      : t('voiceCall.recap.minutes', { count: Math.round(seconds / SECONDS_PER_MINUTE) })
  return `${duration} · ${t('voiceCall.recap.requests', { count: requests.value.length }, requests.value.length)}`
})
const documentLink = computed(() =>
  props.recap.documentId ? `[${props.recap.documentTitle ?? props.recap.documentId}](artifact://${props.recap.documentId})` : null,
)
</script>

<template>
  <section
    :aria-label="t('voiceCall.recap.title')"
    :class="['mt-1 w-full max-w-xl border-[1.4px] border-graphite bg-surface px-3 py-2 text-caption shadow-paper', HAND_DRAWN_RADIUS]"
    data-testid="call-recap"
  >
    <header class="flex flex-wrap items-center gap-x-1.5 gap-y-0.5 pb-1">
      <Phone class="size-3.5 shrink-0 text-muted" aria-hidden="true" />
      <h4 class="text-label font-semibold text-ink">{{ t('voiceCall.recap.title') }}</h4>
      <span class="ml-auto text-meta tabular-nums text-muted">{{ summary }}</span>
    </header>
    <MarkdownText v-if="documentLink" class="mt-1 text-small!" :text="documentLink" />
    <ul class="divide-y divide-line/70">
      <li
        v-for="request in requests"
        :key="request.sentAt"
        class="grid grid-cols-[0.875rem_minmax(0,1fr)_auto] items-start gap-x-2 py-1.5"
        data-testid="call-recap-request"
        :data-status="request.status"
      >
        <component :is="STATUS_ICONS[request.status].icon" :class="['mt-0.5 size-3.5', STATUS_ICONS[request.status].tone]" aria-hidden="true" />
        <div class="flex min-w-0 flex-col wrap-break-word">
          <p class="line-clamp-2 text-caption font-medium leading-snug text-ink">
            {{ request.outcome || t(`voiceCall.recap.fallback.${request.status}`) }}
          </p>
          <p
            class="line-clamp-1 text-meta leading-snug text-muted"
            :title="t('voiceCall.recap.asked', { speech: request.text })"
          >
            {{ t('voiceCall.recap.asked', { speech: request.text }) }}
          </p>
        </div>
        <span class="pt-px text-meta whitespace-nowrap text-muted">{{ t(`voiceCall.recap.status.${request.status}`) }}</span>
      </li>
    </ul>
  </section>
</template>
