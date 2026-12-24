<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, onUnmounted, ref, watch } from 'vue'
import type { RailPage } from '../../../shell/railNav'
import UiImageViewer from '../../../ui/UiImageViewer.vue'
import AttachmentChips from '../../attachments/AttachmentChips.vue'
import { useErrorBalloon } from '../../balloon/useErrorBalloon'
import DictationWordStream from '../../transcription/DictationWordStream.vue'
import MicrophoneButton from '../../transcription/MicrophoneButton.vue'
import CommandMenu from '../CommandMenu.vue'
import AttachFilesButton from '../composer/AttachFilesButton.vue'
import type { ComposerAttachments } from '../composer/composerTypes'
import HighlightSegments from '../composer/HighlightSegments.vue'
import RecipientPicker from '../composer/RecipientPicker.vue'
import { useComposerRecipient } from '../composer/useComposerRecipient'
import { useComposerVoice } from '../composer/useComposerVoice'
import { useHighlightSegments } from '../composer/useHighlightSegments'
import { useInlineAttachments } from '../composer/useInlineAttachments'
import { mentionSegments, mentionSpans } from '../composerMentions'
import { queueSuffix } from '../composerPlaceholder'
import type { Agent } from '../events'
import MentionMenu from '../MentionMenu.vue'
import TaskMentionMenu from '../TaskMentionMenu.vue'
import { useConnection } from '../useConnection'
import { useConversationDrafts } from '../useConversationDrafts'
import { useFeed } from '../useFeed'
import { useRequests } from '../useRequests'
import { useRoster } from '../useRoster'
import { captureSelection, restoreSelection, type FieldSelection } from './composerFocus'
import type { DeliveryMode } from './deliveryMode'
import DeliveryModeToggle from './DeliveryModeToggle.vue'
import ExpandEditorButton from './ExpandEditorButton.vue'
import { useBarPlaceholder } from './useBarPlaceholder'
import StartVoiceCallButton from './voiceCall/StartVoiceCallButton.vue'
import { useComposerMenus } from './useComposerMenus'

const props = defineProps<{
  canAsk: boolean
  interacting: boolean
  inlinePermission: boolean
  railPage: RailPage | null
  pill: HTMLElement | null
  attachments: ComposerAttachments
  ultraExpanded?: boolean
}>()

const emit = defineEmits<{
  'menu-open': [open: boolean]
  submit: []
  'open-modal': []
  dictating: [active: boolean]
}>()

// Deve casar com o pl-2 do campo e do espelho, para o menu cair sobre o @.
const FIELD_PADDING_X = 8
// Devem casar com o w-65 do MentionMenu, w-80 do TaskMentionMenu e o w-75 do CommandMenu.
const MENU_WIDTH_BY_KIND = { mention: 260, task: 320, command: 300 } as const
const TEXTAREA_MAX_HEIGHT_PX = 176
const PILL_ULTRA_CLASSES =
  'flex w-full min-w-0 flex-wrap items-center gap-1.5 rounded-[20px] bg-surface-2 px-3.5 py-2.5 focus-within:ring-2 focus-within:ring-accent focus-within:outline-none'
const PILL_CLASSES =
  'flex h-8.5 min-w-28 flex-1 items-center rounded-full bg-surface-2 pl-1.5 focus-within:outline-2 focus-within:outline-solid focus-within:outline-accent'
const TEXTAREA_CLASSES =
  'max-h-44 min-h-18 w-full resize-none bg-transparent py-0.5 text-label leading-relaxed text-ink caret-ink outline-none placeholder:text-muted selection:bg-accent/25 disabled:opacity-40'
const INPUT_CLASSES =
  'relative h-full w-full bg-transparent pl-2 pr-3.5 text-label text-transparent caret-ink outline-none placeholder:text-muted selection:bg-accent/25 selection:text-transparent disabled:opacity-40'

const connection = useConnection()
const feed = useFeed()
const requests = useRequests()
const roster = useRoster()
const draft = defineModel<string>('draft', { required: true })
const confirmed = defineModel<Set<Agent>>('confirmed', { required: true })
const deliveryMode = defineModel<DeliveryMode>('deliveryMode', { default: 'auto' })
const agentPickerOpen = defineModel<boolean>('agentPickerOpen', { default: false })
// Passagem de foco entre o input da barra e o textarea do modo super estendido, que são instâncias diferentes deste componente.
const handoff = defineModel<FieldSelection | null>('handoff', { default: null })
const caret = ref(0)
const scrollLeft = ref(0)
const menuLeft = ref(0)
const inputRef = ref<HTMLInputElement | HTMLTextAreaElement | null>(null)
const wrapperRef = ref<HTMLElement | null>(null)
const measureRef = ref<HTMLElement | null>(null)
const locked = computed(() => connection.checking)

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

const draftState = { draft, caret, confirmed, placeCaret }
const menus = useComposerMenus({ draft, caret, confirmed, locked, placeCaret })
const { menuKind, activeMatch, menuOpen } = menus
const recipientPicker = useComposerRecipient({ ...draftState, insertAtCaret: menus.insertAtCaret })
const voice = useComposerVoice(draftState)
const inline = useInlineAttachments({ draft, placeCaret, attachments: props.attachments, field: inputRef, disabled: () => false })
const highlightSegments = useHighlightSegments(draft, props.attachments)
const { placeholder, recipient } = useBarPlaceholder(() => props.railPage, recipientPicker.spans)
// O corretor do navegador sublinharia o rótulo dos chips.
const hasChips = computed(() => highlightSegments.value.some((segment) => segment.kind !== 'text'))
const composerHidden = computed(() => !props.interacting || (props.inlinePermission && draft.value === ''))
const showDeliveryToggle = computed(() => {
  const trimmed = draft.value.trim()
  if (trimmed === '' || trimmed.startsWith('/btw')) return false
  return recipient.value !== null && recipient.value !== 'ember'
})
// Pedido só com menções para um agente ocupado avisa que vai para a fila.
const queueHint = computed(() => {
  const target = recipient.value
  if (draft.value.trim() === '' || target === null || feed.stateOf(target) === 'idle') return null
  const onlyMentions = mentionSegments(draft.value, recipientPicker.spans.value).every(
    (segment) => segment.agent !== null || segment.text.trim() === '',
  )
  return onlyMentions ? queueSuffix() : null
})

const { reportError } = useErrorBalloon()

watch(
  () => voice.voice.state.value !== 'idle' || voice.voice.needsSetup.value,
  (active) => emit('dictating', active),
)
watch(
  () => voice.voice.error.value,
  (err) => {
    if (err) reportError(err)
  },
)
// O campo é desmontado offline; sem o false final o pai ficaria com o menu aberto sem menu visível.
watch(menuOpen, (open) => emit('menu-open', open), { immediate: true })
// A chamada de voz desmonta o campo no meio de um ditado: sem o false a barra ficaria presa aberta.
onUnmounted(() => {
  emit('menu-open', false)
  emit('dictating', false)
})

watch(draft, (text) => {
  const present = new Set(mentionSpans(text, confirmed.value).map((span) => span.agent))
  if (present.size !== confirmed.value.size) confirmed.value = present
})

watch([activeMatch, scrollLeft], async () => {
  await nextTick()
  menuLeft.value = anchorLeft()
})

watch(
  () => requests.pendingMention,
  () => {
    const requested = roster.agents.find((agent) => agent.id === requests.takePendingMention())
    if (requested !== undefined) menus.insertAtCaret(requested)
  },
)

function anchorLeft(): number {
  const wrapper = wrapperRef.value
  const measure = measureRef.value
  const pill = props.pill
  if (wrapper === null || measure === null || pill === null) return 0
  const atX = wrapper.offsetLeft + FIELD_PADDING_X + measure.offsetWidth - scrollLeft.value
  const width = MENU_WIDTH_BY_KIND[menuKind.value ?? 'mention']
  return Math.max(0, Math.min(atX, pill.clientWidth - width))
}

function isFocused(): boolean {
  return document.activeElement === inputRef.value
}

function autoResizeTextarea(): void {
  const element = inputRef.value
  if (!(element instanceof HTMLTextAreaElement)) return
  element.style.height = 'auto'
  element.style.height = `${Math.min(element.scrollHeight, TEXTAREA_MAX_HEIGHT_PX)}px`
}

watch([draft, () => props.ultraExpanded], () => void nextTick(autoResizeTextarea))
watch(() => useConversationDrafts().focusRequest, () => void nextTick(() => placeCaret(draft.value.length)))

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
  menus.onKeydown(event)
  if (event.defaultPrevented) return
  if (event.key === 'Enter' && !event.shiftKey && !menuOpen.value) {
    event.preventDefault()
    emit('submit')
  }
}

defineExpose({ isFocused, selectRecipient: recipientPicker.select })
</script>

<template>
  <div v-if="canAsk && !composerHidden" :class="ultraExpanded ? PILL_ULTRA_CLASSES : PILL_CLASSES">
    <AttachFilesButton :disabled="attachments.saving.value || locked" @press="attachments.pickFiles()" />
    <RecipientPicker
      v-if="roster.agents.length > 0"
      v-model:open="agentPickerOpen"
      :selected="recipientPicker.selected.value"
      :counts="recipientPicker.queuedCounts.value"
      :count-label="recipientPicker.queueCountLabel"
      :disabled="locked"
      :title="recipientPicker.tooltip.value"
      test-id="action-bar-agent-picker"
      @select="recipientPicker.pick"
    />
    <AttachmentChips
      :attachments="inline.leading.value"
      :saving="attachments.saving.value"
      :transcribing-id="voice.transcribingId.value"
      class="max-w-[45%]"
      @remove="attachments.remove($event)"
      @transcribe="void voice.transcribeAttachment($event)"
    />
    <div v-if="ultraExpanded" ref="wrapperRef" class="relative order-first w-full min-w-0 basis-full">
      <div v-if="voice.voice.liveWords.value.length > 0" class="mb-1.5 rounded-sm border border-line/70 bg-surface px-2.5 py-1.5 text-label leading-relaxed">
        <DictationWordStream :words="voice.voice.liveWords.value" />
      </div>
      <textarea
        ref="inputRef"
        v-model="draft"
        rows="3"
        role="combobox"
        aria-autocomplete="list"
        :aria-expanded="menuOpen"
        :aria-controls="menuOpen && menus.menuCount.value > 0 ? menus.listboxId : undefined"
        :aria-activedescendant="menus.activeOptionId.value"
        :class="TEXTAREA_CLASSES"
        :placeholder="voice.voice.liveWords.value.length > 0 ? '' : placeholder"
        :disabled="locked"
        @keydown="onTextareaKeydown"
        @keydown.backspace="inline.onBackspace"
        @input="syncCaret"
        @click="syncCaret"
        @keyup="syncCaret"
        @select="syncCaret"
        @scroll="syncCaret"
        @blur="menus.dismissMenu"
        @paste="inline.onPaste"
      />
      <span ref="measureRef" class="pointer-events-none invisible absolute whitespace-pre">{{ draft.slice(0, activeMatch?.start ?? 0) }}</span>
    </div>
    <div v-else ref="wrapperRef" class="relative h-full min-w-0 flex-1 overflow-hidden rounded-r-full">
      <div
        aria-hidden="true"
        class="pointer-events-none absolute inset-y-0 left-0 z-10 flex items-center whitespace-pre pl-2 pr-3.5 text-label"
        :style="{ transform: `translateX(${-scrollLeft}px)` }"
      >
        <HighlightSegments
          :segments="highlightSegments"
          :live-words="voice.voice.liveWords.value"
          :space-before-live="voice.needsSpaceBeforeLive.value"
          :preview-src-of="inline.previewSrcOf"
          @expand="inline.expand"
          @remove="inline.removeInline"
        />
        <span v-if="queueHint" class="text-muted">{{ queueHint }}</span>
        <span ref="measureRef" class="invisible absolute whitespace-pre">{{ draft.slice(0, activeMatch?.start ?? 0) }}</span>
      </div>
      <input
        ref="inputRef"
        v-model="draft"
        role="combobox"
        aria-autocomplete="list"
        :aria-expanded="menuOpen"
        :aria-controls="menuOpen && menus.menuCount.value > 0 ? menus.listboxId : undefined"
        :aria-activedescendant="menus.activeOptionId.value"
        :class="INPUT_CLASSES"
        :spellcheck="!hasChips"
        :placeholder="voice.voice.liveWords.value.length > 0 ? '' : placeholder"
        :disabled="locked"
        @keydown="menus.onKeydown"
        @keydown.backspace="inline.onBackspace"
        @input="syncCaret"
        @click="syncCaret"
        @keyup="syncCaret"
        @select="syncCaret"
        @scroll="syncCaret"
        @blur="menus.dismissMenu"
        @paste="inline.onPaste"
      />
    </div>
    <MicrophoneButton
      :state="voice.voice.state.value"
      :elapsed-seconds="voice.voice.elapsedSeconds.value"
      :needs-setup="voice.voice.needsSetup.value"
      :no-signal="voice.voice.noSignal.value"
      :error="voice.voice.error.value"
      :disabled="locked"
      test-id="action-bar-mic"
      @toggle="void voice.toggleMicrophone()"
      @setup-complete="void voice.toggleMicrophone()"
      @dismiss-setup="voice.voice.needsSetup.value = false"
    />
    <StartVoiceCallButton :disabled="locked" />
    <ExpandEditorButton v-if="ultraExpanded" data-testid="composer-expand-modal" @press="emit('open-modal')" />
    <DeliveryModeToggle v-if="showDeliveryToggle" v-model="deliveryMode" :recipient="recipient" />
  </div>
  <CommandMenu
    v-if="menuOpen && menuKind === 'command'"
    :id="menus.listboxId"
    :commands="menus.commandMatches.value"
    :active-index="menus.highlightedIndex.value"
    :left="menuLeft"
    @choose="menus.chooseCommand"
  />
  <TaskMentionMenu
    v-else-if="menuOpen && menuKind === 'task'"
    :id="menus.listboxId"
    :tasks="menus.taskMatches.value"
    :active-index="menus.highlightedIndex.value"
    :left="menuLeft"
    @choose="menus.chooseMentionTask"
  />
  <MentionMenu
    v-else-if="menuOpen"
    :id="menus.listboxId"
    :items="menus.mentionItems.value"
    :active-index="menus.highlightedIndex.value"
    :left="menuLeft"
    @choose="menus.chooseMentionItem"
  />
  <UiImageViewer
    :src="inline.expanded.value ? (inline.previews.value[inline.expanded.value.path] ?? null) : null"
    :alt="inline.expanded.value?.name ?? ''"
    @close="inline.expanded.value = null"
  />
</template>
