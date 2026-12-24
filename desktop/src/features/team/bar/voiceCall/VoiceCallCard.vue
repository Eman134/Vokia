<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../../ui/UiButton.vue'
import UiCloseButton from '../../../../ui/UiCloseButton.vue'
import UiField from '../../../../ui/UiField.vue'
import { useBalloons } from '../../../balloon/useBalloons'
import DecisionCard from '../../../decisions/DecisionCard.vue'
import AgentPortrait from '../../AgentPortrait.vue'
import MarkdownText from '../../MarkdownText.vue'
import { agentName } from '../../agents'
import { useCallInbox } from './useCallInbox'
import { useVoiceCallStore, type VoiceCallTarget } from './useVoiceCallStore'

defineProps<{ target: VoiceCallTarget }>()

const PORTRAIT_SIZE = 20

const { t } = useI18n()
const call = useVoiceCallStore()
const balloons = useBalloons()
const { cards, card, acceptsVoice, notice, reply } = useCallInbox()
const typed = ref('')

const hint = computed(() => {
  if (!acceptsVoice.value) return t('voiceCall.card.touchHint')
  return call.muted ? t('voiceCall.card.mutedHint') : t('voiceCall.card.voiceHint')
})

function submitTyped(): void {
  const text = typed.value.trim()
  if (text === '') return
  typed.value = ''
  call.typedRequest = { text }
}

// Decisão não fecha com Escape: o agente está parado esperando por ela.
function onKeydown(event: KeyboardEvent): void {
  if (event.key !== 'Escape' || event.defaultPrevented || card.value) return
  if (notice.value) balloons.dismiss(notice.value.id)
  else call.dismissReply()
}

onMounted(() => window.addEventListener('keydown', onKeydown))
onUnmounted(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <aside
    v-if="card || notice || reply"
    class="pointer-events-auto absolute bottom-full left-1/2 z-40 mb-3 max-h-[50vh] w-[min(27rem,100%)] -translate-x-1/2 overflow-y-auto rounded-md border border-line bg-surface p-3 shadow-paper"
    aria-live="polite"
    data-testid="voice-call-card"
  >
    <template v-if="card">
      <ul>
        <DecisionCard :key="card.key" :card="card" :spoken="call.spokenAnswer" class="border-0! p-0!" />
      </ul>
      <p class="mt-2 flex items-center justify-between gap-2 border-t border-line pt-2 text-tiny text-muted">
        <span data-testid="voice-call-card-hint">{{ hint }}</span>
        <span v-if="cards.length > 1" class="shrink-0">{{ t('team.permissions.oneOf', { count: cards.length }) }}</span>
      </p>
    </template>

    <template v-else-if="notice">
      <p class="text-label font-semibold text-danger">{{ notice.title }}</p>
      <p v-if="notice.text" class="text-caption text-muted">{{ notice.text }}</p>
      <div class="mt-2 flex flex-wrap justify-end gap-1.5">
        <UiButton
          v-for="action in notice.actions"
          :key="action.id"
          :variant="action.primary ? 'primary' : 'quiet'"
          size="sm"
          :disabled="action.disabled"
          @press="balloons.act(notice.id, action.id)"
        >
          {{ action.label }}
        </UiButton>
      </div>
    </template>

    <template v-else-if="reply">
      <header class="flex items-center gap-2">
        <AgentPortrait :who="target.agent" :size="PORTRAIT_SIZE" class="shrink-0" />
        <span class="min-w-0 flex-1 truncate text-caption font-semibold text-ink">{{ agentName(target.agent) }}</span>
        <UiCloseButton data-testid="voice-call-card-close" @press="call.dismissReply()" />
      </header>
      <MarkdownText :text="reply" agent-mentions class="mt-1.5 text-small text-ink" />
      <UiField
        v-model="typed"
        class="mt-2"
        :label="t('voiceCall.card.replyLabel')"
        data-testid="voice-call-card-reply"
        @keydown.enter.prevent="submitTyped"
      />
    </template>
  </aside>
</template>
