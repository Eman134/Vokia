<script setup lang="ts">
import { onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, Copy } from 'lucide-vue-next'
import MarkdownText from '../MarkdownText.vue'
import type { VoiceCallNote } from './voiceCallBlock'
import { HAND_DRAWN_RADIUS, INK_FOCUS_CLASSES } from '../../../ui/handDrawn'

const props = defineProps<{ agentName: string; notes: VoiceCallNote[]; fullText: string }>()

const COPIED_FEEDBACK_MS = 1500

const { t } = useI18n()
const copied = ref(false)
let copiedTimer: ReturnType<typeof setTimeout> | undefined

async function copyAll(): Promise<void> {
  await navigator.clipboard.writeText(props.fullText)
  copied.value = true
  clearTimeout(copiedTimer)
  copiedTimer = setTimeout(() => {
    copied.value = false
  }, COPIED_FEEDBACK_MS)
}

onUnmounted(() => clearTimeout(copiedTimer))
</script>

<template>
  <section
    :aria-label="t('voiceCall.message.sentWith', { agent: agentName })"
    :class="['mt-1 flex w-full max-w-xl flex-col gap-2 border-[1.4px] border-graphite bg-surface px-3.5 py-3 text-label', HAND_DRAWN_RADIUS]"
    data-testid="voice-call-details"
  >
    <div class="flex flex-wrap items-center justify-between gap-x-3 gap-y-1">
      <h4 class="font-semibold text-ink">{{ t('voiceCall.message.sentWith', { agent: agentName }) }}</h4>
      <button
        type="button"
        :class="['inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-sm border border-line px-2 text-caption text-muted hover:text-ink', INK_FOCUS_CLASSES]"
        @click="void copyAll()"
      >
        <Check v-if="copied" class="size-3.5 text-ok" aria-hidden="true" />
        <Copy v-else class="size-3.5" aria-hidden="true" />
        {{ copied ? t('common.copied') : t('voiceCall.message.copyAll') }}
      </button>
    </div>
    <dl class="flex flex-col gap-2">
      <div v-for="note in notes" :key="note.label" class="grid gap-x-3 sm:grid-cols-[7rem_minmax(0,1fr)]">
        <dt class="text-muted">{{ note.label }}</dt>
        <dd class="min-w-0 wrap-break-word text-ink"><MarkdownText class="text-label!" :text="note.value" /></dd>
      </div>
    </dl>
  </section>
</template>
