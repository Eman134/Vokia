<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useConnection } from '../useConnection'
import { useFeed } from '../useFeed'
import { useFlow } from '../useFlow'
import { useRequests } from '../useRequests'
import { agentName } from '../agents'
import { captureSelection, restoreSelection, type FieldSelection } from './composerFocus'
import { useRoster } from '../useRoster'
import { useTeamStatus } from '../useTeamStatus'
import { placeholderFor, queueSuffix } from '../composerPlaceholder'
import {
  composerHighlightSegments,
  findAttachmentMentions,
  findFileMentions,
  findTaskMentions,
  mentionSegments,
  mentionSpans,
  MENTION_TRIGGER,
} from '../composerMentions'
import { findAgentMentions } from '../agentMentions'
import { useBacklog } from '../../backlog/useBacklog'
import { useThreads } from '../useThreads'
import AgentPortrait from '../AgentPortrait.vue'
import ExpandEditorButton from './ExpandEditorButton.vue'
import { flowPlaceholder } from '../flowSteps'
import { screenDestination, screenPlaceholder } from '../screenRecipient'
import { useChannels } from '../../channels/useChannels'
import type { Agent } from '../events'
import type { RailPage } from '../../../shell/railNav'
import { useProjects } from '../../projects/useProjects'
import MentionMenu from '../MentionMenu.vue'
import TaskMentionMenu from '../TaskMentionMenu.vue'
import CommandMenu from '../CommandMenu.vue'
import { useComposerMenus } from './useComposerMenus'
import AttachmentChips from '../../attachments/AttachmentChips.vue'
import InlineAttachmentChip from '../../attachments/InlineAttachmentChip.vue'
import UiImageViewer from '../../../ui/UiImageViewer.vue'
import { useAttachmentPreviews } from '../../attachments/useAttachmentPreviews'
import {
  insertAttachmentMarkers,
  removeAttachmentMarker,
  unplacedAttachments,
  type useComposerAttachments,
} from '../../attachments/useComposerAttachments'
import AgentPicker from '../../agents/AgentPicker.vue'
import UiButton from '../../../ui/UiButton.vue'
import MicrophoneButton from '../../transcription/MicrophoneButton.vue'
import DictationWordStream from '../../transcription/DictationWordStream.vue'
import { getWhisperStatus, transcribeAudio } from '../../transcription/transcriptionApi'
import { insertDictationText, useVoiceRecorder } from '../../transcription/useVoiceRecorder'
import type { Attachment } from '../../attachments/attachmentsApi'

const { t } = useI18n()

const props = defineProps<{
  canAsk: boolean
  interacting: boolean
  inlinePermission: boolean
  railPage: RailPage | null
  pill: HTMLElement | null
  attachments: ReturnType<typeof useComposerAttachments>
  ultraExpanded?: boolean
}>()

const emit = defineEmits<{
  'menu-open': [open: boolean]
  submit: []
  'open-modal': []
  dictating: [active: boolean]
}>()

// O ícone não pode ocupar largura no espelho, senão o texto desalinha do campo: só aparece sobre o @,
// onde cabe no lugar do caractere.
const AT_ICON_SIZE = 12

// Deve casar com o pl-2 do campo e do espelho, para o menu cair sobre o @.
const FIELD_PADDING_X = 8
// Devem casar com o w-65 do MentionMenu, w-80 do TaskMentionMenu e o w-75 do CommandMenu.
const MENU_WIDTH_BY_KIND = { mention: 260, task: 320, command: 300 } as const

const connection = useConnection()
const feed = useFeed()
const requests = useRequests()
const roster = useRoster()
const backlog = useBacklog()
const threads = useThreads()
const channelsStore = useChannels()
const rosterOrder = computed(() => roster.agents.map((profile) => profile.id))
const statusStore = useTeamStatus()
const flow = useFlow()
const projectsStore = useProjects()
const draft = defineModel<string>('draft', { required: true })
const confirmed = defineModel<Set<Agent>>('confirmed', { required: true })
const deliveryMode = defineModel<'auto' | 'now' | 'queue'>('deliveryMode', { default: 'auto' })
const agentPickerOpen = defineModel<boolean>('agentPickerOpen', { default: false })
// Passagem de foco entre o input da barra e o textarea do modo super estendido, que são instâncias diferentes deste componente.
const handoff = defineModel<FieldSelection | null>('handoff', { default: null })
const selectedMentionRecipient = computed<Agent | null>(() => mentionSpans(draft.value, confirmed.value)[0]?.agent ?? null)
const queuedCounts = computed<Record<string, number>>(() => {
  const counts: Record<string, number> = {}
  for (const entry of requests.queue) {
    counts[entry.to] = (counts[entry.to] ?? 0) + 1
  }
  return counts
})
const recipientTooltip = computed(() =>
  selectedMentionRecipient.value
    ? t('team.composer.recipientChange', { name: roster.nameOf(selectedMentionRecipient.value) })
    : t('team.composer.recipientChoose'),
)
function queueCountLabel(count: number): string {
  return t('team.composer.inQueue', { count })
}
function onPickRecipient(agentId: Agent | null): void {
  if (!agentId) return
  void nextTick(() => selectRecipient(agentId))
}
const showDeliveryToggle = computed(() => {
  const trimmed = draft.value.trim()
  if (trimmed === '' || trimmed.startsWith('/btw')) return false
  return recipient.value !== null && recipient.value !== 'ember'
})
function cycleDeliveryMode(): void {
  const order: Array<'auto' | 'now' | 'queue'> = ['auto', 'now', 'queue']
  const idx = order.indexOf(deliveryMode.value)
  deliveryMode.value = order[(idx + 1) % order.length]!
}
const deliveryLabel = computed(() => {
  if (deliveryMode.value === 'now') return t('team.composer.deliveryNow')
  if (deliveryMode.value === 'queue') return t('team.composer.deliveryQueued')
  return recipient.value && feed.stateOf(recipient.value) !== 'idle'
    ? t('team.composer.deliveryQueue')
    : t('team.composer.deliveryAuto')
})
const caret = ref(0)
const scrollLeft = ref(0)
const menuLeft = ref(0)
const inputRef = ref<HTMLInputElement | HTMLTextAreaElement | null>(null)
const wrapperRef = ref<HTMLElement | null>(null)
const measureRef = ref<HTMLElement | null>(null)

const locked = computed(() => connection.checking)
const voice = useVoiceRecorder()
const transcribingAttachmentId = ref<string | null>(null)
const needsSpaceBeforeLive = computed(() => draft.value.length > 0 && !/\s$/.test(draft.value))

async function transcribeAttachedAudio(attachment: Attachment): Promise<void> {
  if (transcribingAttachmentId.value) return
  transcribingAttachmentId.value = attachment.id
  try {
    const status = await getWhisperStatus()
    if (!status.ready) {
      voice.needsSetup.value = true
      return
    }
    const res = await transcribeAudio({ attachmentId: attachment.id })
    if (!res.text.trim()) return
    const { nextDraft, nextCaret } = insertDictationText(draft.value, caret.value, res.text)
    draft.value = nextDraft
    caret.value = nextCaret
    void nextTick(() => {
      const el = inputRef.value
      if (el) {
        el.focus()
        el.setSelectionRange(nextCaret, nextCaret)
      }
    })
  } catch (err) {
    voice.error.value = err instanceof Error ? err.message : String(err)
  } finally {
    transcribingAttachmentId.value = null
  }
}
watch(
  () => voice.state.value !== 'idle' || voice.needsSetup.value,
  (active) => emit('dictating', active),
)

async function toggleMicrophone(): Promise<void> {
  if (voice.state.value === 'idle') {
    await voice.start()
    return
  }
  if (voice.state.value === 'recording') {
    const spoken = await voice.stop()
    if (!spoken) return
    const { nextDraft, nextCaret } = insertDictationText(draft.value, caret.value, spoken)
    draft.value = nextDraft
    caret.value = nextCaret
    void nextTick(() => {
      const el = inputRef.value
      if (el) {
        el.focus()
        el.setSelectionRange(nextCaret, nextCaret)
      }
    })
  }
}
const composerHidden = computed(() => !props.interacting || (props.inlinePermission && draft.value === ''))
const {
  menuKind,
  activeMatch,
  mentionItems,
  taskMatches,
  commandMatches,
  menuCount,
  highlightedIndex,
  menuOpen,
  activeOptionId,
  listboxId,
  chooseMentionItem,
  chooseMentionTask,
  chooseCommand,
  insertAtCaret,
  dismissMenu,
  onKeydown,
} = useComposerMenus({ draft, caret, confirmed, locked, placeCaret })
const placeholder = computed(() =>
  flow.flow !== null
    ? flowPlaceholder(flow.flow)
    : placeholderFor(
        props.railPage,
        projectsStore.selected?.name ?? '',
        statusStore.status,
        statusStore.placeholder,
        screenPlaceholder(
          props.railPage,
          feed.screen,
          agentName,
          channelsStore.channels,
          rosterOrder.value,
          undefined,
          null,
          threads.screenAssignee,
        ),
      ),
)
const { previews: attachmentPreviews, expanded: expandedAttachment } = useAttachmentPreviews(
  () => props.attachments.attachments.value,
)
const leadingAttachments = computed(() =>
  unplacedAttachments(draft.value, props.attachments.attachments.value),
)

function previewSrcOf(id: string): string | null {
  const path = props.attachments.attachments.value.find((a) => a.id === id)?.path
  return path ? (attachmentPreviews.value[path] ?? null) : null
}

function expandInlineAttachment(id: string): void {
  expandedAttachment.value = props.attachments.attachments.value.find((item) => item.id === id) ?? null
}

function removeInlineAttachment(id: string, name: string): void {
  draft.value = removeAttachmentMarker(draft.value, name)
  void props.attachments.remove(id)
}

const spans = computed(() => mentionSpans(draft.value, confirmed.value))
const recipient = computed<Agent | null>(
  () =>
    screenDestination(
      props.railPage,
      feed.screen,
      channelsStore.channels,
      rosterOrder.value,
      spans.value[0]?.agent ?? null,
      threads.screenAssignee,
    ).to,
)
const segments = computed(() => mentionSegments(draft.value, spans.value))
// Só o destaque visual: o destino do pedido continua vindo das menções confirmadas (spans).
const highlightSegments = computed(() =>
  composerHighlightSegments(
    draft.value,
    findAgentMentions(draft.value, roster.agents).map(({ start, end, agent }) => ({ start, end, agent: agent.id })),
    findTaskMentions(draft.value, backlog.items),
    findAttachmentMentions(draft.value, props.attachments.attachments.value),
    findFileMentions(draft.value),
  ),
)
const queueHint = computed(() => {
  if (draft.value.trim() === '') {
    return null
  }
  const target = recipient.value
  if (target === null || feed.stateOf(target) === 'idle') {
    return null
  }
  const onlyMentions = segments.value.every((segment) => segment.agent !== null || segment.text.trim() === '')
  return onlyMentions ? queueSuffix() : null
})

// O campo é desmontado offline; sem o false final o pai ficaria com o menu aberto sem menu visível.
watch(menuOpen, (open) => emit('menu-open', open), { immediate: true })
onUnmounted(() => emit('menu-open', false))

watch(draft, (text) => {
  const present = new Set(mentionSpans(text, confirmed.value).map((span) => span.agent))
  if (present.size !== confirmed.value.size) {
    confirmed.value = present
  }
})

watch([activeMatch, scrollLeft], async () => {
  await nextTick()
  menuLeft.value = anchorLeft()
})

watch(
  () => requests.pendingMention,
  () => {
    const requestedId = requests.takePendingMention()
    const requested = roster.agents.find((agent) => agent.id === requestedId)
    if (requested !== undefined) {
      insertAtCaret(requested)
    }
  },
)

function anchorLeft(): number {
  const wrapper = wrapperRef.value
  const measure = measureRef.value
  const pill = props.pill
  if (wrapper === null || measure === null || pill === null) {
    return 0
  }
  const atX = wrapper.offsetLeft + FIELD_PADDING_X + measure.offsetWidth - scrollLeft.value
  const width = MENU_WIDTH_BY_KIND[menuKind.value ?? 'mention']
  return Math.max(0, Math.min(atX, pill.clientWidth - width))
}

function syncCaret(): void {
  caret.value = inputRef.value?.selectionStart ?? draft.value.length
  scrollLeft.value = inputRef.value?.scrollLeft ?? 0
}

async function placeCaret(position: number): Promise<void> {
  await nextTick()
  inputRef.value?.focus()
  inputRef.value?.setSelectionRange(position, position)
  syncCaret()
}

// Só intercepta quando há arquivo (ex.: print); colar texto segue o caminho padrão do input.
async function onPaste(event: ClipboardEvent): Promise<void> {
  const files = Array.from(event.clipboardData?.files ?? [])
  if (files.length === 0) {
    return
  }
  event.preventDefault()
  const start = inputRef.value?.selectionStart ?? draft.value.length
  const end = inputRef.value?.selectionEnd ?? start
  const saved = await props.attachments.addFiles(files)
  if (saved.length === 0) {
    return
  }
  const next = insertAttachmentMarkers(draft.value, start, end, saved)
  draft.value = next.text
  await placeCaret(next.caret)
}

function onBackspace(event: KeyboardEvent): void {
  const input = inputRef.value
  if (!input || input.selectionStart !== 0 || input.selectionEnd !== 0) return
  const last = props.attachments.attachments.value.at(-1)
  if (!last) return
  event.preventDefault()
  props.attachments.remove(last.id)
}

function isFocused(): boolean {
  return document.activeElement === inputRef.value
}

function selectRecipient(agentId: Agent): void {
  const target = roster.agents.find((agent) => agent.id === agentId)
  if (target === undefined) return
  const firstSpan = spans.value[0]
  if (firstSpan !== undefined) {
    const replacement = `${MENTION_TRIGGER}${target.name}`
    const nextText = `${draft.value.slice(0, firstSpan.start)}${replacement}${draft.value.slice(firstSpan.end)}`
    const nextConfirmed = new Set(confirmed.value)
    nextConfirmed.delete(firstSpan.agent)
    nextConfirmed.add(target.id)
    draft.value = nextText
    confirmed.value = nextConfirmed
    const endPos = firstSpan.start + replacement.length
    const caretPos = nextText.slice(endPos).startsWith(' ') ? endPos + 1 : endPos
    void placeCaret(caretPos)
    return
  }
  insertAtCaret(target)
}

function autoResizeTextarea(): void {
  const el = inputRef.value
  if (!el || !(el instanceof HTMLTextAreaElement)) return
  el.style.height = 'auto'
  el.style.height = `${Math.min(el.scrollHeight, 176)}px`
}

watch([draft, () => props.ultraExpanded], () => {
  void nextTick(autoResizeTextarea)
})

onBeforeUnmount(() => {
  if (inputRef.value !== null && isFocused()) handoff.value = captureSelection(inputRef.value)
})

onMounted(() => {
  if (handoff.value === null || inputRef.value === null) return
  restoreSelection(inputRef.value, handoff.value)
  handoff.value = null
  syncCaret()
})

function onTextareaKeydown(event: KeyboardEvent): void {
  onKeydown(event)
  if (event.defaultPrevented) return
  if (event.key === 'Enter' && !event.shiftKey && !menuOpen.value) {
    event.preventDefault()
    emit('submit')
  }
}

defineExpose({ isFocused, selectRecipient })
</script>

<template>
  <div
    v-if="canAsk && !composerHidden"
    :class="
      ultraExpanded
        ? 'flex w-full min-w-0 flex-wrap items-center gap-1.5 rounded-[20px] bg-surface-2 px-3.5 py-2.5 focus-within:ring-2 focus-within:ring-accent focus-within:outline-none'
        : 'flex h-8.5 min-w-28 flex-1 items-center rounded-full bg-surface-2 pl-1.5 focus-within:outline-2 focus-within:outline-solid focus-within:outline-accent'
    "
  >
    <UiButton
      variant="quiet"
      size="sm"
      class="size-6.5 shrink-0 !px-0 text-muted hover:text-ink"
      :aria-label="t('team.composer.attachLabel')"
      :title="t('team.composer.attachLabel')"
      :disabled="attachments.saving.value || locked"
      @press="attachments.pickFiles()"
    >
      <svg viewBox="0 0 24 24" class="size-3.5 shrink-0" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="m21.4 11.1-9.2 9.2a6 6 0 0 1-8.5-8.5l9.2-9.2a4 4 0 0 1 5.7 5.7l-9.2 9.2a2 2 0 0 1-2.8-2.8l8.5-8.5" />
      </svg>
    </UiButton>
    <AgentPicker
      v-if="roster.agents.length > 0"
      v-model:open="agentPickerOpen"
      :model-value="selectedMentionRecipient"
      :counts="queuedCounts"
      :count-label="queueCountLabel"
      :disabled="locked"
      busy-first
      placement="top"
      floating="absolute"
      trigger-variant="ghost"
      :trigger-class="selectedMentionRecipient ? 'size-6.5 justify-center !px-0 text-accent' : 'size-6.5 justify-center !px-0 text-muted hover:text-ink'"
      :label="t('team.composer.recipientChoose')"
      :title="recipientTooltip"
      test-id="action-bar-agent-picker"
      @select="onPickRecipient"
    >
      <template #trigger>
        <svg
          class="size-3.5 shrink-0"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <circle cx="12" cy="12" r="4" />
          <path d="M16 8v5a3 3 0 0 0 6 0v-1a10 10 0 1 0-4 8" />
        </svg>
      </template>
    </AgentPicker>
    <AttachmentChips
      :attachments="leadingAttachments"
      :saving="attachments.saving.value"
      :transcribing-id="transcribingAttachmentId"
      class="max-w-[45%]"
      @remove="attachments.remove($event)"
      @transcribe="void transcribeAttachedAudio($event)"
    />
    <div
      v-if="ultraExpanded"
      ref="wrapperRef"
      class="order-first basis-full relative w-full min-w-0"
    >
      <div
        v-if="voice.liveWords.value.length > 0"
        class="mb-1.5 rounded-sm border border-line/70 bg-surface px-2.5 py-1.5 text-label leading-relaxed"
      >
        <DictationWordStream :words="voice.liveWords.value" />
      </div>
      <textarea
        ref="inputRef"
        v-model="draft"
        rows="3"
        role="combobox"
        aria-autocomplete="list"
        :aria-expanded="menuOpen"
        :aria-controls="menuOpen && menuCount > 0 ? listboxId : undefined"
        :aria-activedescendant="activeOptionId"
        class="max-h-44 min-h-18 w-full resize-none bg-transparent py-0.5 text-label leading-relaxed text-ink caret-ink outline-none placeholder:text-muted selection:bg-accent/25 disabled:opacity-40"
        :placeholder="voice.liveWords.value.length > 0 ? '' : placeholder"
        :disabled="locked"
        @keydown="onTextareaKeydown"
        @keydown.backspace="onBackspace"
        @input="syncCaret"
        @click="syncCaret"
        @keyup="syncCaret"
        @select="syncCaret"
        @scroll="syncCaret"
        @blur="dismissMenu"
        @paste="onPaste"
      />
      <span ref="measureRef" class="invisible pointer-events-none absolute whitespace-pre">{{
        draft.slice(0, activeMatch?.start ?? 0)
      }}</span>
    </div>
    <div
      v-else
      ref="wrapperRef"
      class="relative h-full min-w-0 flex-1 overflow-hidden rounded-r-full"
    >
      <div
        aria-hidden="true"
        class="pointer-events-none absolute inset-y-0 left-0 z-10 flex items-center whitespace-pre pl-2 pr-3.5 text-label"
        :style="{ transform: `translateX(${-scrollLeft}px)` }"
      >
        <template v-for="(segment, index) in highlightSegments" :key="index">
          <span v-if="segment.kind === 'text'" class="text-ink">{{ segment.text }}</span>
          <span v-else-if="segment.kind === 'task'" :data-task-mention="segment.itemId" class="font-mono text-accent">{{
            segment.text
          }}</span>
          <span
            v-else-if="segment.kind === 'file'"
            :data-file-mention="segment.path"
            class="rounded-sm bg-accent-soft/50 text-accent underline decoration-accent/50 underline-offset-2"
          >{{ segment.text }}</span>
          <InlineAttachmentChip
            v-else-if="segment.kind === 'attachment'"
            :attachment-id="segment.attachmentId"
            :name="segment.name"
            :marker-text="segment.text"
            :preview-src="previewSrcOf(segment.attachmentId)"
            @expand="expandInlineAttachment"
            @remove="removeInlineAttachment"
          />
          <span v-else :data-mention="segment.agent" class="relative text-accent"
            ><template v-if="segment.text.startsWith(MENTION_TRIGGER)"
              ><span class="absolute top-1/2 left-0 -translate-y-1/2"
                ><AgentPortrait :who="segment.agent" :size="AT_ICON_SIZE" /></span
              ><span class="text-transparent">{{ MENTION_TRIGGER }}</span
              >{{ segment.text.slice(MENTION_TRIGGER.length) }}</template
            ><template v-else>{{ segment.text }}</template></span
          >
        </template>
        <template v-if="voice.liveWords.value.length > 0">
          <span v-if="needsSpaceBeforeLive">{{ ' ' }}</span>
          <DictationWordStream :words="voice.liveWords.value" inline />
        </template>
        <span v-if="queueHint" class="text-muted">{{ queueHint }}</span>
        <span ref="measureRef" class="invisible absolute whitespace-pre">{{
          draft.slice(0, activeMatch?.start ?? 0)
        }}</span>
      </div>
      <input
        ref="inputRef"
        v-model="draft"
        role="combobox"
        aria-autocomplete="list"
        :aria-expanded="menuOpen"
        :aria-controls="menuOpen && menuCount > 0 ? listboxId : undefined"
        :aria-activedescendant="activeOptionId"
        class="relative h-full w-full bg-transparent pl-2 pr-3.5 text-label text-transparent caret-ink outline-none placeholder:text-muted selection:bg-accent/25 selection:text-transparent disabled:opacity-40"
        :placeholder="voice.liveWords.value.length > 0 ? '' : placeholder"
        :disabled="locked"
        @keydown="onKeydown"
        @keydown.backspace="onBackspace"
        @input="syncCaret"
        @click="syncCaret"
        @keyup="syncCaret"
        @select="syncCaret"
        @scroll="syncCaret"
        @blur="dismissMenu"
        @paste="onPaste"
      />
    </div>
    <MicrophoneButton
      :state="voice.state.value"
      :elapsed-seconds="voice.elapsedSeconds.value"
      :needs-setup="voice.needsSetup.value"
      :error="voice.error.value"
      :disabled="locked"
      test-id="action-bar-mic"
      @toggle="void toggleMicrophone()"
      @setup-complete="void toggleMicrophone()"
      @dismiss-setup="voice.needsSetup.value = false"
    />
    <ExpandEditorButton v-if="ultraExpanded" data-testid="composer-expand-modal" @press="emit('open-modal')" />
    <button
      v-if="showDeliveryToggle"
      type="button"
      class="mr-1.5 shrink-0 cursor-pointer rounded-full px-2 py-0.5 text-caption font-medium transition-colors"
      :class="
        deliveryMode === 'now'
          ? 'bg-primary-soft text-primary'
          : deliveryMode === 'queue'
            ? 'bg-surface text-ink'
            : 'text-muted hover:text-ink'
      "
      :title="t('team.composer.deliveryModeTitle', { mode: deliveryLabel })"
      :aria-label="t('team.composer.deliveryModeAria', { mode: deliveryLabel })"
      @click="cycleDeliveryMode"
    >
      {{ deliveryLabel }}
    </button>
  </div>
  <CommandMenu
    v-if="menuOpen && menuKind === 'command'"
    :id="listboxId"
    :commands="commandMatches"
    :active-index="highlightedIndex"
    :left="menuLeft"
    @choose="chooseCommand"
  />
  <TaskMentionMenu
    v-else-if="menuOpen && menuKind === 'task'"
    :id="listboxId"
    :tasks="taskMatches"
    :active-index="highlightedIndex"
    :left="menuLeft"
    @choose="chooseMentionTask"
  />
  <MentionMenu
    v-else-if="menuOpen"
    :id="listboxId"
    :items="mentionItems"
    :active-index="highlightedIndex"
    :left="menuLeft"
    @choose="chooseMentionItem"
  />
  <UiImageViewer
    :src="expandedAttachment ? (attachmentPreviews[expandedAttachment.path] ?? null) : null"
    :alt="expandedAttachment?.name ?? ''"
    @close="expandedAttachment = null"
  />
</template>
