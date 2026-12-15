<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { KIND_LABELS, optionMessage } from '../decisions/decisionCopy'
import { useDecisions } from '../decisions/useDecisions'
import { useProjects } from '../projects/useProjects'
import { agentName } from './agents'
import type { Agent } from './events'
import type { InlineDecision } from './inlineDecision'
import MarkdownText from './MarkdownText.vue'
import { useRequests } from './useRequests'

const props = defineProps<{
  decision: InlineDecision
  agent: Agent
  itemId?: string
}>()

const { t } = useI18n()
const decisionsStore = useDecisions()
const requests = useRequests()
const projects = useProjects()

const otherText = ref('')
const answeredWith = ref<string | null>(null)
const detailRequested = ref(false)
const sending = ref(false)

const speakerLabel = computed(() => agentName(props.agent))

const pendingCard = computed(() =>
  decisionsStore.cards.find(
    (card) =>
      card.decisionId !== null &&
      card.agent === props.agent &&
      card.title.trim().toLowerCase() === props.decision.title.trim().toLowerCase(),
  ) ?? null,
)

const displayOptions = computed(() => {
  if (props.decision.options.length > 0) return props.decision.options
  if (props.decision.kind === 'aprovacao') return [t('decisions.approve'), t('team.triage.reject')]
  return []
})

async function submitAnswer(answer: string): Promise<void> {
  const clean = answer.trim()
  if (!clean || sending.value) return
  sending.value = true
  try {
    if (pendingCard.value && pendingCard.value.decisionId !== null) {
      await decisionsStore.answer(
        pendingCard.value.decisionId,
        clean,
        optionMessage(props.decision.kind, speakerLabel.value, clean),
      )
    } else {
      const projectId = projects.selected?.id
      if (projectId !== undefined) {
        const prompt = t('team.inlineDecision.replyPrompt', { title: props.decision.title, answer: clean })
        await requests.send(prompt, props.agent, {
          projectId,
          itemId: props.itemId,
        })
      }
    }
    answeredWith.value = clean
    otherText.value = ''
  } finally {
    sending.value = false
  }
}

async function requestMoreDetail(): Promise<void> {
  if (detailRequested.value || sending.value) return
  const projectId = projects.selected?.id
  if (projectId === undefined) return
  detailRequested.value = true
  const optionsHint =
    displayOptions.value.length > 0
      ? t('team.inlineDecision.detailOptionsHint', { options: displayOptions.value.join(', ') })
      : ''
  const prompt = t('team.inlineDecision.detailPrompt', { title: props.decision.title, optionsHint })
  await requests.send(prompt, props.agent, {
    projectId,
    itemId: props.itemId,
  })
}
</script>

<template>
  <div
    class="mt-1.5 flex w-full max-w-xl flex-col gap-2.5 rounded-md border border-line bg-surface p-3.5 shadow-paper"
    data-testid="inline-decision-card"
  >
    <header class="flex items-start justify-between gap-2">
      <div class="flex min-w-0 flex-col gap-0.5">
        <span class="text-tiny font-semibold uppercase tracking-wider text-accent">
          {{ KIND_LABELS[decision.kind] }}
        </span>
        <h4 class="wrap-break-word text-control font-semibold text-ink">
          {{ decision.title }}
        </h4>
      </div>
      <button
        type="button"
        class="inline-flex shrink-0 cursor-pointer items-center gap-1 rounded-full border border-line bg-surface px-2.5 py-1 text-tiny font-medium text-muted transition-colors hover:border-ink hover:text-ink disabled:opacity-50"
        :class="INK_FOCUS_CLASSES"
        :disabled="detailRequested || sending"
        :title="t('team.inlineDecision.detailTitle')"
        data-testid="inline-decision-detail-btn"
        @click="requestMoreDetail()"
      >
        <span aria-hidden="true">?</span>
        <span>{{ t(detailRequested ? 'team.inlineDecision.detailRequested' : 'team.inlineDecision.detailAction') }}</span>
      </button>
    </header>

    <MarkdownText
      v-if="decision.detail"
      :text="decision.detail"
      agent-mentions
      class="text-caption leading-relaxed text-muted"
    />

    <div
      v-if="answeredWith !== null"
      class="flex items-center gap-2 rounded-sm bg-ok-soft px-3 py-1.5 text-caption font-medium text-ok"
      data-testid="inline-decision-answered"
    >
      <span aria-hidden="true">✓</span>
      <span>{{ t('team.inlineDecision.answered', { answer: answeredWith }) }}</span>
    </div>

    <template v-else>
      <div v-if="displayOptions.length > 0" class="flex flex-wrap gap-1.5" data-testid="inline-decision-options">
        <button
          v-for="option in displayOptions"
          :key="option"
          type="button"
          class="cursor-pointer rounded-sm border border-line bg-paper px-3 py-1.5 text-caption font-medium text-ink transition-[border-color,background-color] duration-150 ease-out hover:border-ink hover:bg-hover disabled:cursor-not-allowed disabled:opacity-50 motion-reduce:transition-none"
          :class="INK_FOCUS_CLASSES"
          :disabled="sending"
          @click="submitAnswer(option)"
        >
          {{ option }}
        </button>
      </div>

      <form
        class="flex items-center gap-1.5"
        data-testid="inline-decision-other-form"
        @submit.prevent="submitAnswer(otherText)"
      >
        <input
          v-model="otherText"
          type="text"
          :placeholder="t('team.inlineDecision.otherPlaceholder')"
          :disabled="sending"
          :class="`h-8 min-w-0 flex-1 rounded-sm border border-line bg-paper px-2.5 text-caption text-ink placeholder:text-muted disabled:cursor-not-allowed disabled:opacity-50 ${INK_FOCUS_CLASSES}`"
          data-testid="inline-decision-other-input"
        />
        <UiButton
          type="submit"
          variant="primary"
          size="sm"
          :disabled="sending || otherText.trim() === ''"
        >
          {{ t('decisions.answer') }}
        </UiButton>
      </form>
    </template>
  </div>
</template>
