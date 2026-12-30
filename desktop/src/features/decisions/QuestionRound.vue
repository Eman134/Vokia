<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiChip from '../../ui/UiChip.vue'
import UiField from '../../ui/UiField.vue'
import { agentName } from '../team/agents'
import {
  emptyRoundAnswers,
  roundAnswerPayload,
  roundAnswerSummary,
  toggleRoundOption,
  type RoundAnswer,
} from './decisionCopy'
import { matchSpokenOption } from '../team/bar/voiceCall/spokenOption'
import { useDecisions, type PanelCard } from './useDecisions'

const props = defineProps<{ card: PanelCard; spoken?: { text: string } | null }>()

const { t } = useI18n()
const decisions = useDecisions()

// Atalho numérico vai até 9: opções além disso só pelo clique.
const MAX_SHORTCUT_OPTIONS = 9
const SEGMENT_CLASSES = 'h-1 flex-1 rounded-full transition-colors'
const SEGMENT_DONE_CLASSES = 'bg-accent'
const SEGMENT_TODO_CLASSES = 'bg-line'
const RECOMMENDED_CLASSES = 'shrink-0 rounded-sm bg-accent-soft px-1.5 py-0.5 text-tiny font-medium text-accent'
const SHORTCUT_CLASSES = 'shrink-0 font-mono text-tiny text-faint'

const root = ref<HTMLElement | null>(null)
const draft = props.card.decisionId === null ? undefined : decisions.roundDrafts.get(props.card.decisionId)
const step = ref(draft?.step ?? 0)
const answers = ref<RoundAnswer[]>(draft?.answers ?? emptyRoundAnswers(props.card.questions))

watch(
  [step, answers],
  () => {
    if (props.card.decisionId !== null) decisions.roundDrafts.set(props.card.decisionId, { step: step.value, answers: answers.value })
  },
  { deep: true },
)

const name = computed(() => agentName(props.card.agent))
const total = computed(() => props.card.questions.length)
const reviewing = computed(() => step.value === total.value)
const question = computed(() => props.card.questions[step.value] ?? null)
const answer = computed(() => answers.value[step.value] ?? null)
const hint = computed(() => {
  if (question.value === null) return ''
  if (question.value.options.length === 0) return t('decisions.round.openHint')
  return question.value.multi ? t('decisions.round.multiHint') : t('decisions.round.singleHint')
})
const typed = computed({
  get: () => answer.value?.text ?? '',
  set: (text: string) => {
    if (answer.value === null) return
    answers.value[step.value] = { ...answer.value, text }
  },
})

function toggle(option: string): void {
  if (question.value === null || answer.value === null) return
  answers.value[step.value] = toggleRoundOption(question.value, answer.value, option)
}

async function goTo(index: number): Promise<void> {
  step.value = Math.min(Math.max(index, 0), total.value)
  await nextTick()
  root.value?.focus()
}

function send(): void {
  if (props.card.decisionId === null) return
  decisions.answer(
    props.card.decisionId,
    roundAnswerPayload(answers.value),
    t('decisions.round.sentMessage', { agent: name.value, subject: props.card.title }),
  )
}

function dismiss(): void {
  if (props.card.decisionId === null) return
  decisions.dismiss(props.card.decisionId, t('decisions.dismissedBy', { agent: name.value }))
}

function advance(): void {
  if (reviewing.value) send()
  else void goTo(step.value + 1)
}

// Resposta falada preenche a pergunta da vez e avança; na última, envia sem parar na revisão.
watch(
  () => props.spoken,
  (spoken) => {
    if (!spoken) return
    const index = Math.min(step.value, total.value - 1)
    const current = props.card.questions[index]
    const previous = answers.value[index]
    if (!current || !previous) return
    const option = matchSpokenOption(current.options, spoken.text)
    if (option === null) answers.value[index] = { ...previous, text: [previous.text.trim(), spoken.text].filter(Boolean).join(' ') }
    else if (!previous.selected.includes(option)) answers.value[index] = toggleRoundOption(current, previous, option)
    if (index === total.value - 1) send()
    else void goTo(index + 1)
  },
)

function onKeydown(event: KeyboardEvent): void {
  const typing = event.target instanceof HTMLInputElement
  if (event.key === 'Enter') {
    event.preventDefault()
    advance()
    return
  }
  // Sem passo anterior o Escape segue adiante (fecha o painel, por exemplo).
  if (event.key === 'Escape' && step.value > 0) {
    event.preventDefault()
    event.stopPropagation()
    void goTo(step.value - 1)
    return
  }
  if (typing || question.value === null) return
  const index = Number.parseInt(event.key, 10) - 1
  const option = question.value.options[index]
  if (Number.isInteger(index) && index < MAX_SHORTCUT_OPTIONS && option !== undefined) {
    event.preventDefault()
    toggle(option)
  }
}
</script>

<template>
  <div
    ref="root"
    tabindex="-1"
    class="mt-2 flex flex-col gap-2.5 outline-none"
    data-testid="question-round"
    @keydown="onKeydown"
  >
    <div class="flex flex-col gap-1.5">
      <div class="flex items-center justify-between gap-2 text-tiny text-muted">
        <span class="shrink-0 whitespace-nowrap" data-testid="question-round-progress">
          {{ reviewing ? t('decisions.round.reviewTitle') : t('decisions.round.progress', { current: step + 1, total }) }}
        </span>
        <span :class="[SHORTCUT_CLASSES, 'min-w-0 truncate']" :title="t('decisions.round.keyboardHint')">{{ t('decisions.round.keyboardHint') }}</span>
      </div>
      <div class="flex gap-1" aria-hidden="true">
        <span
          v-for="index in total"
          :key="index"
          :class="[SEGMENT_CLASSES, index - 1 < step ? SEGMENT_DONE_CLASSES : SEGMENT_TODO_CLASSES]"
        />
      </div>
    </div>

    <template v-if="question && answer">
      <div class="flex flex-col gap-1">
        <p class="wrap-break-word text-label font-semibold text-ink" data-testid="question-round-title">{{ question.title }}</p>
        <p class="text-caption text-muted">{{ hint }}</p>
      </div>
      <div v-if="question.options.length > 0" class="flex flex-wrap items-center gap-1.5" role="group" :aria-label="question.title">
        <span v-for="(option, index) in question.options" :key="option" class="inline-flex max-w-full items-center gap-1">
          <UiChip :label="option" :selected="answer.selected.includes(option)" @press="toggle(option)" />
          <span v-if="index < MAX_SHORTCUT_OPTIONS" :class="SHORTCUT_CLASSES" aria-hidden="true">{{ index + 1 }}</span>
          <span v-if="question.recommended === option" :class="RECOMMENDED_CLASSES">{{ t('decisions.round.recommended') }}</span>
        </span>
      </div>
      <UiField
        v-model="typed"
        :label="question.options.length > 0 ? t('decisions.round.otherLabel') : t('decisions.otherFieldLabel')"
        data-testid="question-round-text"
      />
    </template>

    <ol v-else class="flex flex-col gap-1.5" data-testid="question-round-review">
      <li v-for="(item, index) in card.questions" :key="index" class="flex items-start gap-2 rounded-sm bg-surface-2 px-2.5 py-1.5">
        <div class="flex min-w-0 flex-1 flex-col">
          <span class="wrap-break-word text-caption font-medium text-ink">{{ index + 1 }}. {{ item.title }}</span>
          <span class="wrap-break-word text-caption" :class="roundAnswerSummary(answers[index]) ? 'text-ink' : 'text-faint'">
            {{ roundAnswerSummary(answers[index]) || t('decisions.round.skipped') }}
          </span>
        </div>
        <UiButton variant="quiet" size="sm" @press="goTo(index)">{{ t('decisions.round.edit') }}</UiButton>
      </li>
    </ol>

    <div class="flex items-center justify-end gap-2 pt-1">
      <UiButton variant="quiet" size="sm" class="mr-auto" data-testid="decision-dismiss" @press="dismiss">
        {{ t('decisions.dismiss') }}
      </UiButton>
      <UiButton variant="quiet" size="sm" :disabled="step === 0" @press="goTo(step - 1)">
        {{ t('decisions.round.back') }}
      </UiButton>
      <UiButton variant="approve" size="sm" data-testid="question-round-advance" @press="advance">
        {{ reviewing ? t('decisions.round.send') : step === total - 1 ? t('decisions.round.review') : t('decisions.round.next') }}
      </UiButton>
    </div>
  </div>
</template>
