<script setup lang="ts">
import { Check } from 'lucide-vue-next'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiChip from '../../ui/UiChip.vue'
import UiField from '../../ui/UiField.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiStateGlyph from '../../ui/UiStateGlyph.vue'
import { useNavigation } from '../../shell/useNavigation'
import { extractAttachments } from '../attachments/attachmentBlock'
import { COLUMN_LABEL } from '../backlog/backlogTypes'
import { useBacklog } from '../backlog/useBacklog'
import { agentName } from '../team/agents'
import AgentPortrait from '../team/AgentPortrait.vue'
import MarkdownText from '../team/MarkdownText.vue'
import { PORTRAIT_SIZES } from '../team/portraitArt'
import { useRoster } from '../team/useRoster'
import {
  acceptsTypedAnswer,
  actionsFor,
  answerLabel,
  choiceOptions,
  chosenAnswer as pickAnswer,
  isCheckpoint,
  KIND_LABELS,
  motiveAnswer,
  optionMessage,
  PERMISSION_ALWAYS,
  PERMISSION_DENY,
  type CardAction,
} from './decisionCopy'
import QuestionRound from './QuestionRound.vue'
import { useDismissAlertOnSight } from './useDismissAlertOnSight'
import { useDecisions, type PanelCard, type ResolvedEntry } from './useDecisions'

const props = defineProps<{
  card: PanelCard
  compact?: boolean
  asMessage?: boolean
  attached?: boolean
  previousText?: string
  resolved?: ResolvedEntry
  spoken?: { text: string } | null
}>()

const { t } = useI18n()
const decisions = useDecisions()
const backlog = useBacklog()
const navigation = useNavigation()
const roster = useRoster()
const root = ref<HTMLElement | null>(null)
useDismissAlertOnSight(root, () => props.card.decisionId)
const selected = ref<string | null>(null)
const otherText = ref('')
const motiveAction = ref<CardAction | null>(null)
const motiveText = ref('')

const name = computed(() => agentName(props.card.agent))
const role = computed(() => roster.profileOf(props.card.agent)?.role)
const actions = computed(() => actionsFor(props.card.kind, name.value, props.card.options))
const checkpoint = computed(() => isCheckpoint(props.card.kind, props.card.options))
const isRound = computed(() => props.card.questions.length > 0)
const isChoice = computed(() => !isRound.value && acceptsTypedAnswer(props.card.kind, props.card.options.length))
const options = computed(() => choiceOptions(props.card.kind, props.card.options))
const resolvedAnswer = computed(() => answerLabel(props.card.questions, props.resolved?.answer ?? ''))
const subject = computed(() => (props.card.kind === 'permissao' ? props.card.detail : props.card.title))
const chosenAnswer = computed(() => pickAnswer(selected.value, otherText.value))
const isAttentionKind = computed(
  () => props.card.kind === 'permissao' || props.card.kind === 'consentimento',
)
const normalizedPrevious = computed(() => props.previousText?.trim() ?? '')
const showTitle = computed(
  () => !(props.attached && normalizedPrevious.value !== '' && props.card.title.trim() === normalizedPrevious.value),
)
const showDetail = computed(
  () =>
    Boolean(props.card.detail) &&
    !(props.attached && normalizedPrevious.value !== '' && props.card.detail.trim() === normalizedPrevious.value),
)
const isReviewCard = computed(() => props.card.kind === 'validacao' || props.card.kind === 'revisao')
const validationTask = computed(() =>
  isReviewCard.value && props.card.itemId
    ? backlog.items.find((item) => item.id === props.card.itemId) ?? null
    : null,
)
const validationDescription = computed(() => {
  const raw = validationTask.value?.description
  if (!raw) return ''
  return extractAttachments(raw).text.trim()
})
const validationCriteria = computed(() => {
  const criteria = validationTask.value?.criteria ?? []
  if (criteria.length === 0) return null
  const done = criteria.filter((c) => c.done).length
  return t('decisions.criteriaCount', { done, total: criteria.length })
})

watch(otherText, (text) => {
  if (text.trim() !== '') selected.value = null
})

function choose(option: string): void {
  selected.value = option
  otherText.value = ''
}

function run(action: CardAction): void {
  if (action.motive) {
    motiveAction.value = action
    motiveText.value = ''
    return
  }
  const message = action.message(name.value, subject.value)
  if (props.card.permissionId !== null) {
    decisions.answerPermission(
      props.card.permissionId,
      action.answer !== PERMISSION_DENY,
      message,
      action.answer === PERMISSION_ALWAYS,
    )
  } else if (props.card.decisionId !== null) {
    decisions.answer(props.card.decisionId, action.answer, message)
  }
}

function submitMotive(): void {
  const action = motiveAction.value
  if (action === null || motiveText.value.trim() === '' || props.card.decisionId === null) return
  decisions.answer(props.card.decisionId, motiveAnswer(action, motiveText.value), action.message(name.value, subject.value))
  motiveAction.value = null
}

function viewValidationCard(): void {
  const itemId = props.card.itemId
  if (props.card.decisionId !== null) {
    decisions.dismiss(props.card.decisionId, t('decisions.validationOpened', { title: props.card.title }))
  }
  decisions.open = false
  if (itemId) {
    navigation.openCard(itemId)
  } else {
    navigation.goTo('backlog')
  }
}

function submitChoice(): void {
  const text = chosenAnswer.value
  if (text === '' || props.card.decisionId === null || props.card.kind === 'permissao') {
    return
  }
  decisions.answer(props.card.decisionId, text, optionMessage(props.card.kind, name.value, text))
}

function dismissChoice(): void {
  if (props.card.decisionId === null) return
  decisions.dismiss(props.card.decisionId, t('decisions.dismissedBy', { agent: name.value }))
}
</script>

<template>
  <li
    ref="root"
    class="min-w-0 list-none"
    :class="
      asMessage
        ? attached
          ? 'pl-[38px] pt-0.5'
          : 'flex items-start gap-2.5'
        : ['rounded-md border px-3 py-2.5', compact ? 'border-accent/40 bg-accent-soft/30' : 'border-line bg-surface']
    "
    :data-testid="`decision-card-${card.key}`"
    :data-kind="card.kind"
    :data-attached="attached ? 'true' : undefined"
  >
    <AgentPortrait
      v-if="asMessage && !attached"
      :who="card.agent"
      :size="PORTRAIT_SIZES.chat"
      emotion="atento"
      animated
      class="mt-0.5 shrink-0"
    />
    <div
      :class="
        asMessage
          ? attached
            ? 'flex min-w-0 max-w-[80ch] flex-1 flex-col gap-1.5 border-l-2 border-line pl-3 py-1'
            : 'flex min-w-0 max-w-[80ch] flex-1 flex-col gap-1.5'
          : 'contents'
      "
    >
      <div v-if="asMessage && !attached" class="flex flex-wrap items-baseline gap-x-1.5 gap-y-0.5">
        <span class="text-control font-semibold text-ink">{{ name }}</span>
        <span v-if="role" class="text-small text-muted">{{ role }}</span>
        <span class="text-small" :class="isAttentionKind ? 'text-warn-text' : 'text-muted'">· {{ KIND_LABELS[card.kind] }}</span>
      </div>
      <div v-else-if="asMessage && attached" class="flex flex-wrap items-baseline gap-x-1.5 gap-y-0.5">
        <span class="text-tiny font-medium" :class="isAttentionKind ? 'text-warn-text' : 'text-muted'">{{ KIND_LABELS[card.kind] }}</span>
        <span v-if="showTitle" class="wrap-break-word text-caption font-medium text-ink">· {{ card.title }}</span>
      </div>
      <div :class="asMessage ? 'flex flex-col gap-1.5' : 'contents'">
        <template v-if="!asMessage">
          <p class="text-tiny text-muted">{{ KIND_LABELS[card.kind] }}</p>
          <p class="flex items-start gap-1.5 wrap-break-word text-label font-semibold text-ink">
            <AgentPortrait :who="card.agent" :size="PORTRAIT_SIZES.stack" emotion="atento" animated class="mt-0.5 shrink-0" />
            <span class="min-w-0">{{ name }} · {{ card.title }}</span>
          </p>
        </template>
        <p v-else-if="!attached" class="wrap-break-word text-body font-medium text-ink">
          {{ card.title }}
        </p>
    <div
      v-if="isReviewCard"
      class="mt-2 flex flex-col gap-1.5 rounded-sm border border-line bg-surface-2 p-2.5"
      data-testid="validation-mini-card"
    >
      <div class="flex items-center gap-1.5 text-tiny">
        <span class="size-2 shrink-0 rounded-full bg-accent" aria-hidden="true" />
        <span class="rounded-sm bg-surface px-1.5 py-0.5 font-mono font-bold text-ink">
          {{ validationTask?.publicId ?? validationTask?.id ?? card.itemId ?? 'task' }}
        </span>
        <span v-if="validationTask?.column" class="rounded-sm bg-surface px-1.5 py-0.5 text-muted">
          {{ COLUMN_LABEL[validationTask.column] }}
        </span>
        <span v-if="validationCriteria" class="ml-auto text-muted tabular-nums">{{ validationCriteria }}</span>
      </div>
      <p class="text-caption font-semibold text-ink">{{ validationTask?.title ?? card.title }}</p>
      <MarkdownText
        v-if="card.kind === 'revisao' && card.detail"
        :text="card.detail"
        :project-id="card.projectId"
        class="max-h-64 overflow-y-auto text-meta! leading-[1.35] text-ink"
      />
      <p v-else-if="validationDescription" class="line-clamp-3 text-meta leading-[1.35] text-muted">
        {{ validationDescription }}
      </p>
    </div>
    <MarkdownText v-else-if="showDetail" :text="card.detail" :project-id="card.projectId" tasks class="text-caption! text-muted" />
    <template v-if="resolved">
      <div v-if="asMessage" class="mt-1 flex flex-wrap items-center gap-2 text-caption">
        <span class="inline-flex items-center gap-1.5 font-medium" :class="resolved.sent ? 'text-ok' : 'text-accent'" :data-testid="resolved.sent ? 'decision-sent-status' : 'decision-sending-status'">
          <UiStateGlyph v-if="resolved.sent" state="done" tone="ok" :size="13" still />
          <UiStateGlyph v-else state="send" tone="accent" :size="13" />
          <span v-if="resolvedAnswer">{{ resolvedAnswer }} ·</span>
          {{ resolved.sent ? t('decisions.sentToAgent') : t('decisions.sendingToAgent') }}
        </span>
        <div v-if="!resolved.sent && resolved.decisionId !== null" class="flex items-center gap-1.5">
          <UiButton variant="quiet" size="sm" @press="decisions.undo(resolved.decisionId)">
            {{ t('decisions.undo') }}
          </UiButton>
          <UiButton variant="primary" size="sm" @press="decisions.flush(resolved.decisionId)">
            {{ t('decisions.sendNow') }}
          </UiButton>
        </div>
      </div>
      <template v-else>
        <div v-if="card.options.length > 0" class="mt-2.5 grid grid-cols-1 gap-1.5 sm:grid-cols-2">
          <div
            v-for="option in card.options"
            :key="option"
            class="flex items-center gap-2 rounded-sm border px-2.5 py-2 text-left text-small"
            :class="
              resolved.answer === option
                ? 'border-ok bg-ok-soft/75 font-semibold text-ink'
                : 'border-line bg-surface-2/60 text-muted opacity-70'
            "
          >
            <span
              class="grid size-4 shrink-0 place-items-center rounded-full border"
              :class="resolved.answer === option ? 'border-ok bg-ok text-accent-ink' : 'border-graphite/50'"
            >
              <UiIcon v-if="resolved.answer === option" :icon="Check" :size="10" />
            </span>
            <span class="min-w-0 flex-1 wrap-break-word">{{ option }}</span>
          </div>
        </div>
        <div
          v-else-if="resolvedAnswer"
          class="mt-2.5 flex items-center gap-2 rounded-sm border border-ok bg-ok-soft/60 px-2.5 py-1.5 text-small text-ink"
        >
          <UiIcon :icon="Check" :size="13" class="shrink-0 text-ok" />
          <span class="min-w-0 flex-1 wrap-break-word font-medium">{{ resolvedAnswer }}</span>
        </div>
        <div class="mt-2.5 flex flex-wrap items-center justify-between gap-2 border-t border-line/70 pt-2">
          <span
            v-if="!resolved.sent"
            class="inline-flex items-center gap-1.5 text-caption font-medium text-accent"
            data-testid="decision-sending-status"
          >
            <UiStateGlyph state="send" tone="accent" :size="13" />
            {{ t('decisions.sendingToAgent') }}
          </span>
          <span
            v-else
            class="inline-flex items-center gap-1.5 text-caption font-medium text-ok"
            data-testid="decision-sent-status"
          >
            <UiStateGlyph state="done" tone="ok" :size="13" still />
            {{ t('decisions.sentToAgent') }}
          </span>
          <div v-if="!resolved.sent && resolved.decisionId !== null" class="flex items-center gap-1.5">
            <UiButton variant="quiet" size="sm" @press="decisions.undo(resolved.decisionId)">
              {{ t('decisions.undo') }}
            </UiButton>
            <UiButton variant="primary" size="sm" @press="decisions.flush(resolved.decisionId)">
              {{ t('decisions.sendNow') }}
            </UiButton>
          </div>
        </div>
      </template>
    </template>
    <QuestionRound v-else-if="isRound" :card="card" :spoken="spoken" />
    <template v-else-if="isChoice">
      <div v-if="options.length > 0" class="mt-2.5 flex flex-wrap gap-1.5">
        <UiChip
          v-for="option in options"
          :key="option"
          :label="option"
          :selected="selected === option"
          @press="choose(option)"
        />
      </div>
      <UiField v-model="otherText" class="mt-2.5" :label="t('decisions.otherFieldLabel')" @keydown.enter.prevent="submitChoice" />
      <div class="mt-1.5 flex items-center justify-end gap-2">
        <span v-if="card.kind === 'escolha' && chosenAnswer === ''" class="mr-auto text-caption text-muted">{{ t('decisions.chooseHint') }}</span>
        <UiButton variant="quiet" size="sm" :class="!asMessage && !(card.kind === 'escolha' && chosenAnswer === '') && 'mr-auto'" data-testid="decision-dismiss" @press="dismissChoice">
          {{ t('decisions.dismiss') }}
        </UiButton>
        <UiButton variant="approve" size="sm" :disabled="chosenAnswer === ''" @press="submitChoice">
          {{ card.kind === 'escolha' ? t('decisions.choose') : t('decisions.answer') }}
        </UiButton>
      </div>
    </template>
    <div v-else-if="motiveAction" class="mt-2 flex flex-col gap-2">
      <UiField
        v-model="motiveText"
        :label="t('decisions.motiveLabel', { action: motiveAction.label })"
        data-testid="decision-motive"
        @keydown.enter.prevent="submitMotive"
        @keydown.escape.prevent="motiveAction = null"
      />
      <div class="flex items-center justify-end gap-2">
        <UiButton variant="quiet" size="sm" @press="motiveAction = null">{{ t('common.cancel') }}</UiButton>
        <UiButton variant="primary" size="sm" :disabled="motiveText.trim() === ''" @press="submitMotive">
          {{ t('decisions.motiveSend') }}
        </UiButton>
      </div>
    </div>
    <div v-else class="mt-2 flex flex-wrap gap-2">
      <UiButton
        v-if="isReviewCard && !checkpoint"
        variant="primary"
        size="sm"
        data-testid="validation-view-card"
        @press="viewValidationCard"
      >
        {{ t('decisions.view') }}
      </UiButton>
      <UiButton
        v-for="action in actions"
        :key="action.id"
        :variant="action.variant"
        size="sm"
        :disabled="action.disabled"
        @press="run(action)"
      >
        {{ action.label }}
      </UiButton>
      <UiButton v-if="card.decisionId !== null" variant="quiet" size="sm" data-testid="decision-dismiss" @press="dismissChoice">
        {{ t('decisions.dismiss') }}
      </UiButton>
    </div>
      </div>
    </div>
  </li>
</template>
