<script setup lang="ts">
import { onUnmounted, ref, toRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, Copy, Link2 } from 'lucide-vue-next'
import type { VokiaMessage } from '../events'
import { useRequests } from '../useRequests'
import { withoutPrototypeTargets } from './prototypeRequestBlock'
import { withoutVoiceCall } from './voiceCallBlock'
import { HOVER_ACTION_CLASSES } from './messageStyle'
import { useMessageMeta } from './useMessageMeta'

const props = withDefaults(defineProps<{ message: VokiaMessage; copyId?: boolean; quoteLabelKey?: string }>(), {
  copyId: true,
  quoteLabelKey: 'team.message.quoteMessage',
})
const emit = defineEmits<{ graph: [] }>()

const COPIED_FEEDBACK_MS = 1500

const { t } = useI18n()
const requests = useRequests()
const meta = useMessageMeta(toRef(props, 'message'))
const copied = ref(false)
const copiedText = ref(false)
let copiedTimer: ReturnType<typeof setTimeout> | undefined
let copiedTextTimer: ReturnType<typeof setTimeout> | undefined

async function copyRef(): Promise<void> {
  await navigator.clipboard.writeText(meta.refId.value)
  copied.value = true
  clearTimeout(copiedTimer)
  copiedTimer = setTimeout(() => {
    copied.value = false
  }, COPIED_FEEDBACK_MS)
}

async function copyMessageText(): Promise<void> {
  if (!props.message.text) return
  await navigator.clipboard.writeText(withoutPrototypeTargets(withoutVoiceCall(props.message.text)))
  copiedText.value = true
  clearTimeout(copiedTextTimer)
  copiedTextTimer = setTimeout(() => {
    copiedText.value = false
  }, COPIED_FEEDBACK_MS)
}

function quote(): void {
  requests.requestQuote({ author: meta.author.value, text: withoutPrototypeTargets(withoutVoiceCall(props.message.text)), itemId: props.message.itemId })
}

onUnmounted(() => {
  clearTimeout(copiedTimer)
  clearTimeout(copiedTextTimer)
})
</script>

<template>
  <button
    v-if="copyId"
    type="button"
    :class="HOVER_ACTION_CLASSES"
    :title="copied ? t('team.message.copiedId') : t('team.message.copyId', { id: meta.refId.value })"
    :aria-label="t('team.message.copyId', { id: meta.refId.value })"
    data-testid="message-copy-id-btn"
    @click.stop="void copyRef()"
  >
    <Check v-if="copied" class="size-3.5 text-ok" aria-hidden="true" />
    <Link2 v-else class="size-3.5" aria-hidden="true" />
  </button>
  <button
    type="button"
    :class="HOVER_ACTION_CLASSES"
    :title="copiedText ? t('common.copied') : t('common.copy')"
    :aria-label="t('common.copy')"
    data-testid="message-copy-text-btn"
    @click.stop="void copyMessageText()"
  >
    <Check v-if="copiedText" class="size-3.5 text-ok" aria-hidden="true" />
    <Copy v-else class="size-3.5" aria-hidden="true" />
  </button>
  <button
    type="button"
    :class="HOVER_ACTION_CLASSES"
    :title="t(quoteLabelKey)"
    :aria-label="t(quoteLabelKey)"
    data-testid="message-quote-btn"
    @click.stop="quote()"
  >
    <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d="M3 6.5h4v4H3zM9 6.5h4v4H9zM7 6.5c0-2 1-3 2-3.5M13 6.5c0-2 1-3 2-3.5" />
    </svg>
  </button>
  <button
    type="button"
    :class="HOVER_ACTION_CLASSES"
    :title="t('team.message.viewGraph')"
    :aria-label="t('team.message.viewGraph')"
    data-testid="message-graph-btn"
    @click.stop="emit('graph')"
  >
    <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <circle cx="3.5" cy="4" r="1.5" />
      <circle cx="12.5" cy="4" r="1.5" />
      <circle cx="8" cy="12" r="1.5" />
      <path d="M4.8 4.8 7 10.7M11.2 4.8 9 10.7M5 4h6" />
    </svg>
  </button>
</template>
