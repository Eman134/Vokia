<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowUp,
  Clock,
  Eraser,
  Hash,
  MessageSquare,
  Pencil,
  Search,
  X,
} from 'lucide-vue-next'
import { useProjectPages } from '../../../shell/pagesIsland/useProjectPages'
import { useShellLayout } from '../../../shell/useShellLayout'
import { INK_FOCUS_CLASSES, SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../../ui/pageLayout'
import UiIcon from '../../../ui/UiIcon.vue'
import UiImageViewer from '../../../ui/UiImageViewer.vue'
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import AttachmentChips from '../../attachments/AttachmentChips.vue'
import ContextGraphModal from '../../memory/ContextGraphModal.vue'
import { type ExecutionMode } from '../../permissions/executionModes'
import { useExecutionMode } from '../../permissions/useExecutionMode'
import ProjectContextPicker from '../../projects/ProjectContextPicker.vue'
import { useProjects } from '../../projects/useProjects'
import { usePrototypeEditor } from '../../prototype/usePrototypeEditor'
import ActionBar from '../../team/ActionBar.vue'
import { useBarPlacement } from '../../team/bar/useBarPlacement'
import { useFlow } from '../../team/useFlow'
import ExpandEditorButton from '../../team/bar/ExpandEditorButton.vue'
import { wantsExpandedComposer } from '../../team/bar/expandedDraft'
import PromptEditorModal from '../../team/bar/PromptEditorModal.vue'
import CommandMenu from '../../team/CommandMenu.vue'
import AttachFilesButton from '../../team/composer/AttachFilesButton.vue'
import ComposerCard from '../../team/composer/ComposerCard.vue'
import HighlightSegments from '../../team/composer/HighlightSegments.vue'
import EmptyFeedGuide from '../../team/conversation/EmptyFeedGuide.vue'
import DropPreview from '../../team/conversationComposer/DropPreview.vue'
import FileMentionMenu from '../../team/conversationComposer/FileMentionMenu.vue'
import MentionMenu from '../../team/MentionMenu.vue'
import QuoteMention from '../../team/QuoteMention.vue'
import TaskMentionMenu from '../../team/TaskMentionMenu.vue'
import { useRoster } from '../../team/useRoster'
import MicrophoneButton from '../../transcription/MicrophoneButton.vue'
import type { EphemeralMessage, EphemeralRoom } from './ephemeralApi'
import EphemeralMessageList from './EphemeralMessageList.vue'
import GitRefPicker, { type SelectedGitRef } from './GitRefPicker.vue'
import { CLEANUP_OPTIONS, DEFAULT_CLEANUP_HOURS, isCleanupSelected } from './roomCleanup'
import RoomExecutionModePicker from './RoomExecutionModePicker.vue'
import ThreadTargetPicker from './ThreadTargetPicker.vue'
import { useEphemeral } from './useEphemeral'
import { useEphemeralComposer } from './useEphemeralComposer'
import type { ThreadModelSelection } from './useThreadTargetCatalog'

const props = defineProps<{
  room: EphemeralRoom
}>()

const PROVIDERS = [
  { id: 'claude', label: 'Claude' },
  { id: 'codex', label: 'Codex' },
  { id: 'gemini', label: 'Gemini' },
  { id: 'opencode', label: 'OpenCode' },
  { id: 'antigravity', label: 'Antigravity' },
] as const

const FIELD_WRAP_CLASSES = 'relative w-full min-w-0 overflow-hidden'
const FIELD_TEXT_CLASSES = 'font-sans text-body leading-5 [overflow-wrap:break-word]'
const FIELD_SHARED_CLASSES = `relative block field-sizing-content min-h-9 w-full min-w-0 resize-none border-0 bg-transparent ${FIELD_TEXT_CLASSES} ${HIDDEN_SCROLLBAR_CLASSES} text-transparent caret-ink outline-none placeholder:text-faint selection:bg-accent/25 selection:text-transparent`
const FIELD_COLLAPSED_CLASSES = `${FIELD_SHARED_CLASSES} max-h-36`
const FIELD_EXPANDED_CLASSES = `${FIELD_SHARED_CLASSES} max-h-56`
const MIRROR_SHARED_CLASSES = `pointer-events-none absolute inset-0 z-10 overflow-hidden whitespace-pre-wrap ${FIELD_TEXT_CLASSES}`
const PILL_DRAG_OVER_CLASSES = 'border-dashed! border-ink-pen! bg-accent-soft/35! ring-2 ring-ink-pen/30'
const PILL_DROP_TARGET_CLASSES = 'border-dashed! border-accent/60! bg-accent-soft/15!'
const MENU_CLASSES = 'bottom-full mb-1.5'
const JUMP_TO_END_ICON = 'M8 3.5v9M4 8.5L8 12.5 12 8.5'
const JUMP_TO_END_BUTTON_CLASSES = `absolute bottom-4 right-5 z-20 inline-flex size-9 cursor-pointer items-center justify-center rounded-full border border-line bg-surface text-ink shadow-paper transition-colors hover:border-graphite hover:bg-surface-2 ${INK_FOCUS_CLASSES}`
const BOTTOM_THRESHOLD_PX = 48

const { t } = useI18n()
const projects = useProjects()
const roster = useRoster()
const ephemeral = useEphemeral()
const executionModeStore = useExecutionMode()
const shellLayout = useShellLayout()
const projectPages = useProjectPages()
const prototypeEditor = usePrototypeEditor()
const { overPrototype } = useBarPlacement()
const flow = useFlow()
const hasSubActions = computed(
  () => !flow.active && (prototypeEditor.active || (shellLayout.pagesPlacement === 'subbar' && projectPages.available)),
)

const roomRef = computed(() => props.room)
const emptyDraftInput = ref<HTMLTextAreaElement>()
const activeDraftInput = ref<HTMLTextAreaElement | null>(null)
const emptyMirror = ref<HTMLElement>()
const activeMirror = ref<HTMLElement>()
const scrollContainer = ref<HTMLElement>()
const searchInput = ref<HTMLInputElement>()
const followingEnd = ref(true)
const searchOpen = ref(false)
const searchQuery = ref('')
const stopping = ref(false)
const graphMsg = ref<EphemeralMessage | null>(null)
const editingTitle = ref(false)
const titleDraft = ref('')
const titleInput = ref<HTMLInputElement>()
const ttlMenuOpen = ref(false)
const promptModalOpen = ref(false)
const selectedRef = ref<SelectedGitRef | null>(null)

const roomThreadKey = computed(() => `room:${props.room.id}`)
const executionMode = computed<ExecutionMode>({
  get: () => executionModeStore.modeForThread(roomThreadKey.value, props.room.projectId),
  set: (next) => executionModeStore.setForThread(roomThreadKey.value, next, props.room.projectId),
})

const messages = computed(() => ephemeral.displayMessagesOf(props.room.id))
const hasMessages = computed(() => messages.value.length > 0)
const pendingTurn = computed(() => ephemeral.pendingOf(props.room.id))
const queuedMessages = computed(() => ephemeral.queuedOf(props.room.id))
const turnError = computed(() => ephemeral.errorOf(props.room.id))

const currentProjectName = computed(() => {
  if (props.room.projectId === null) return null
  return projects.projects.find((p) => p.id === props.room.projectId)?.name ?? null
})
const providerLabel = computed(
  () => PROVIDERS.find((p) => p.id === (props.room.providerId ?? 'claude'))?.label ?? 'Claude',
)
const activeTtlShort = computed(() => {
  if (!props.room.isTemporary) return ''
  const hours = props.room.autoCleanupHours ?? DEFAULT_CLEANUP_HOURS
  return CLEANUP_OPTIONS.find((o) => o.hours === hours)?.short || `${hours}h`
})

function scrollToBottom(behavior: ScrollBehavior = 'smooth', force = false): void {
  if (!force && !followingEnd.value) return
  void nextTick(() => {
    const el = scrollContainer.value
    if (!el) return
    el.scrollTo({ top: el.scrollHeight, behavior })
    followingEnd.value = true
  })
}

function onScroll(): void {
  const el = scrollContainer.value
  if (!el) return
  const distanceFromEnd = el.scrollHeight - el.scrollTop - el.clientHeight
  followingEnd.value = distanceFromEnd <= BOTTOM_THRESHOLD_PX
}

const composer = useEphemeralComposer({
  room: roomRef,
  providerLabel,
  hasMessages,
  selectedRef,
  executionMode,
  emptyInput: emptyDraftInput,
  activeInput: activeDraftInput,
  emptyMirror,
  activeMirror,
  onAfterSend: () => scrollToBottom('smooth', true),
})
const { draft, pendingQuote, attachments, voice, menus, fileTrigger, inline, highlight, drop } = composer

const PLACEHOLDER = computed(() => t('workHub.composerPlaceholder'))
const expanded = computed(() => wantsExpandedComposer(draft.value))
const hasChips = computed(() => highlight.value.some((segment) => segment.kind !== 'text'))
const canSend = computed(
  () => (draft.value.trim() !== '' || attachments.attachments.value.length > 0) && !attachments.saving.value,
)
const pillClasses = computed(() => [
  drop.isDragOver.value
    ? PILL_DRAG_OVER_CLASSES
    : drop.showDropTarget.value
      ? PILL_DROP_TARGET_CLASSES
      : '',
])

watch(
  () => props.room.id,
  (id) => {
    ttlMenuOpen.value = false
    followingEnd.value = true
    void ephemeral.loadMessages(id).then(() => scrollToBottom('auto', true))
  },
  { immediate: true },
)

watch(
  [
    () => messages.value.length,
    () => pendingTurn.value?.phase,
    () => pendingTurn.value?.activity?.tools.length,
    () => queuedMessages.value.length,
    () => turnError.value,
  ],
  () => scrollToBottom('smooth'),
)

function onGlobalKeydown(event: KeyboardEvent): void {
  if (event.altKey || event.shiftKey || !(event.ctrlKey || event.metaKey)) return
  if (event.key.toLowerCase() !== 'f') return
  if (!hasMessages.value) return
  event.preventDefault()
  searchOpen.value = true
  void nextTick(() => searchInput.value?.focus())
}

onMounted(() => window.addEventListener('keydown', onGlobalKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onGlobalKeydown))

function closeSearch(): void {
  searchOpen.value = false
  searchQuery.value = ''
}

function closePromptModal(): void {
  promptModalOpen.value = false
  void composer.placeCaret(draft.value.length)
}

function submitFromModal(): void {
  promptModalOpen.value = false
  void composer.send()
}

async function stopActiveTurn(): Promise<void> {
  if (stopping.value) return
  stopping.value = true
  try {
    await ephemeral.stopTurn(props.room.id)
  } finally {
    stopping.value = false
  }
}

function quoteMessage(msg: EphemeralMessage): void {
  const author = msg.fromAgent === 'user' ? t('workHub.you') : (roster.nameOf(msg.fromAgent) || msg.fromAgent)
  composer.pendingQuote.value = { author, text: msg.text }
  void composer.placeCaret(draft.value.length)
}

function startRenameTitle(): void {
  titleDraft.value = props.room.title
  editingTitle.value = true
  void nextTick(() => {
    titleInput.value?.focus()
    titleInput.value?.select()
  })
}

async function commitRenameTitle(): Promise<void> {
  if (!editingTitle.value) return
  editingTitle.value = false
  const next = titleDraft.value.trim()
  if (next && next !== props.room.title) {
    await ephemeral.rename(props.room.id, next)
  }
}

function cancelRenameTitle(): void {
  editingTitle.value = false
}

async function onTargetSelect(selection: ThreadModelSelection): Promise<void> {
  const nextKind = selection.kind === 'team' ? 'channel' : 'chat'
  try {
    await ephemeral.setTarget(
      props.room.id,
      nextKind,
      selection.members,
      selection.providerId,
      selection.model,
    )
    ephemeral.setError(props.room.id, null)
  } catch (e) {
    ephemeral.setError(props.room.id, String(e))
  }
}

async function setRoomProject(nextId: number | null): Promise<void> {
  await ephemeral.setProject(props.room.id, nextId)
}

async function selectCleanup(hours: number | null): Promise<void> {
  ttlMenuOpen.value = false
  if (hours === null) {
    await ephemeral.setTemporary(props.room.id, false, null)
  } else {
    await ephemeral.setTemporary(props.room.id, true, hours)
  }
}

async function clearConversation(): Promise<void> {
  await ephemeral.clearRoom(props.room.id)
}

function applySuggestion(prompt: string): void {
  draft.value = prompt
  void composer.placeCaret(prompt.length)
}
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col overflow-hidden bg-paper" @click="ttlMenuOpen = false">
    <div
      v-if="hasMessages"
      class="flex items-center justify-between gap-2 border-b border-line px-4 py-2"
    >
      <div class="group/title flex min-w-0 items-center gap-2">
        <Hash v-if="room.kind === 'channel'" class="size-3.5 shrink-0 text-muted" />
        <Clock v-else-if="room.isTemporary" class="size-3.5 shrink-0 text-muted" />
        <MessageSquare v-else class="size-3.5 shrink-0 text-accent" />
        <input
          v-if="editingTitle"
          ref="titleInput"
          v-model="titleDraft"
          type="text"
          maxlength="80"
          class="h-6 min-w-0 flex-1 rounded-sm border border-accent bg-surface px-1.5 text-caption font-semibold text-ink outline-none"
          @keydown.enter.prevent="void commitRenameTitle()"
          @keydown.esc.prevent="cancelRenameTitle()"
          @blur="void commitRenameTitle()"
        />
        <template v-else>
          <h2
            class="cursor-pointer truncate text-caption font-semibold text-ink hover:underline"
            :title="t('common.rename')"
            @click="startRenameTitle"
          >
            {{ room.title }}
          </h2>
          <button
            type="button"
            class="inline-flex size-5 shrink-0 cursor-pointer items-center justify-center rounded-sm text-muted opacity-0 transition-opacity hover:bg-hover hover:text-ink group-hover/title:opacity-100 focus-visible:opacity-100"
            :title="t('common.rename')"
            :aria-label="t('common.rename')"
            @click="startRenameTitle"
          >
            <Pencil class="size-3" />
          </button>
        </template>
      </div>
      <div class="flex items-center gap-1.5">
        <button
          type="button"
          :title="t('workHub.searchPlaceholder')"
          :aria-label="t('workHub.searchPlaceholder')"
          class="inline-flex cursor-pointer items-center gap-1 rounded-md px-2 py-1 text-tiny text-muted transition-colors hover:bg-hover hover:text-ink"
          @click="searchOpen = !searchOpen; if (searchOpen) void nextTick(() => searchInput?.focus())"
        >
          <Search class="size-3.5" />
        </button>
        <button
          type="button"
          title="Limpar contexto (/clear)"
          aria-label="Limpar contexto (/clear)"
          class="inline-flex cursor-pointer items-center gap-1 rounded-md px-2 py-1 text-tiny text-muted transition-colors hover:bg-hover hover:text-ink"
          @click="clearConversation"
        >
          <Eraser class="size-3.5" />
          <span>/clear</span>
        </button>
      </div>
    </div>

    <div
      v-if="hasMessages && searchOpen"
      class="flex items-center gap-2 border-b border-line bg-surface px-4 py-1.5"
    >
      <Search class="size-3.5 shrink-0 text-muted" />
      <input
        ref="searchInput"
        v-model="searchQuery"
        type="text"
        :placeholder="t('workHub.searchPlaceholder')"
        class="min-w-0 flex-1 bg-transparent text-caption text-ink outline-none placeholder:text-faint"
        @keydown.esc.prevent="closeSearch"
      />
      <button
        type="button"
        :aria-label="t('common.close')"
        class="inline-flex size-5 cursor-pointer items-center justify-center rounded-sm text-muted hover:bg-hover hover:text-ink"
        @click="closeSearch"
      >
        <X class="size-3.5" />
      </button>
    </div>

    <div class="relative flex min-h-0 flex-1 flex-col">
      <div
        ref="scrollContainer"
        class="flex min-h-0 flex-1 flex-col overflow-y-auto px-4 py-4"
        @scroll="onScroll"
      >
        <div
          v-if="!hasMessages"
          class="m-auto flex w-full max-w-[76ch] flex-col items-center gap-6"
        >
          <div class="flex flex-col items-center gap-1.5 text-center">
            <h1 class="text-title font-semibold tracking-tight text-ink">
              {{
                currentProjectName
                  ? t('workHub.headingProject', { project: currentProjectName })
                  : t('workHub.headingGlobal')
              }}
            </h1>
            <p class="text-caption text-muted">
              {{
                currentProjectName
                  ? t('workHub.subtitleProject')
                  : t('workHub.subtitleGlobal')
              }}
            </p>
          </div>

          <div class="flex w-full flex-col gap-5">
            <div class="flex flex-col items-center">
              <EmptyFeedGuide intercept-apply @pick="applySuggestion" />
            </div>

            <ComposerCard
              :card-class="pillClasses"
              @dragover.prevent="drop.onDragOver"
              @dragleave="drop.onDragLeave"
              @drop.prevent="drop.onDrop"
            >
              <template #menus>
                <MentionMenu
                  v-if="menus.menuOpen.value && menus.menuKind.value === 'mention'"
                  :id="menus.listboxId"
                  :items="menus.mentionItems.value"
                  :active-index="menus.highlightedIndex.value"
                  :left="0"
                  :class="MENU_CLASSES"
                  @choose="menus.chooseMentionItem"
                />
                <TaskMentionMenu
                  v-else-if="menus.menuOpen.value && menus.menuKind.value === 'task'"
                  :id="menus.listboxId"
                  :tasks="menus.taskMatches.value"
                  :active-index="menus.highlightedIndex.value"
                  :left="0"
                  :class="MENU_CLASSES"
                  @choose="menus.chooseMentionTask"
                />
                <CommandMenu
                  v-else-if="menus.menuOpen.value && menus.menuKind.value === 'command'"
                  :id="menus.listboxId"
                  :commands="menus.commandMatches.value"
                  :active-index="menus.highlightedIndex.value"
                  :left="0"
                  :class="MENU_CLASSES"
                  @choose="menus.chooseCommand"
                />
                <FileMentionMenu
                  v-else-if="fileTrigger.match.value !== null"
                  :paths="fileTrigger.matches.value"
                  @choose="fileTrigger.choose"
                />
              </template>

              <template #chips>
                <QuoteMention v-if="pendingQuote" :author="pendingQuote.author" :text="pendingQuote.text" @remove="pendingQuote = null" />
                <DropPreview
                  v-if="drop.showDropTarget.value"
                  :over="drop.isDragOver.value"
                  :label="drop.draggingLabel.value"
                  :icon="drop.draggingIcon.value"
                />
                <AttachmentChips
                  v-if="inline.leading.value.length > 0 || attachments.saving.value"
                  :attachments="inline.leading.value"
                  :saving="attachments.saving.value"
                  :transcribing-id="voice.transcribingId.value"
                  @remove="attachments.remove($event)"
                  @transcribe="void voice.transcribeAttachment($event)"
                />
              </template>

              <template #field>
                <div :class="FIELD_WRAP_CLASSES">
                  <div ref="emptyMirror" aria-hidden="true" :class="MIRROR_SHARED_CLASSES">
                    <HighlightSegments
                      :segments="highlight"
                      :live-words="voice.voice.liveWords.value"
                      :space-before-live="voice.needsSpaceBeforeLive.value"
                      :preview-src-of="inline.previewSrcOf"
                      @expand="inline.expand"
                      @remove="inline.removeInline"
                    />
                  </div>
                  <textarea
                    ref="emptyDraftInput"
                    v-model="draft"
                    rows="2"
                    :spellcheck="!hasChips"
                    :placeholder="voice.voice.liveWords.value.length > 0 ? '' : PLACEHOLDER"
                    :class="expanded ? FIELD_EXPANDED_CLASSES : FIELD_COLLAPSED_CLASSES"
                    @keydown="composer.onKeydown"
                    @keydown.backspace="inline.onBackspace"
                    @input="composer.syncCaret"
                    @click="composer.syncCaret"
                    @keyup="composer.syncCaret"
                    @select="composer.syncCaret"
                    @scroll="composer.syncCaret"
                    @blur="menus.dismissMenu"
                    @paste="inline.onPaste"
                  />
                </div>
              </template>

              <template #left>
                <AttachFilesButton
                  icon-class="size-4"
                  :disabled="attachments.saving.value"
                  @press="attachments.pickFiles()"
                />
                <ExpandEditorButton
                  v-if="expanded"
                  data-testid="ephemeral-empty-composer-expand"
                  @press="promptModalOpen = true"
                />
                <div class="relative flex items-center" @click.stop>
                  <button
                    type="button"
                    :class="[
                      'inline-flex h-7 cursor-pointer items-center gap-1 rounded-full px-2 text-tiny transition-colors',
                      room.isTemporary
                        ? 'bg-accent-soft/70 text-ink font-medium'
                        : 'text-muted hover:bg-hover hover:text-ink',
                    ]"
                    :title="room.isTemporary ? `Auto-exclusão após ${activeTtlShort} inativo` : 'Definir como temporária'"
                    aria-label="Auto-exclusão por inatividade"
                    @click="ttlMenuOpen = !ttlMenuOpen"
                  >
                    <Clock class="size-3.5" />
                    <span v-if="room.isTemporary" class="font-mono text-tiny">{{ activeTtlShort }}</span>
                  </button>
                  <div
                    v-if="ttlMenuOpen"
                    class="absolute bottom-full left-0 z-20 mb-1.5 flex w-40 flex-col rounded-md border border-line bg-surface p-1 shadow-paper"
                  >
                    <button
                      v-for="opt in CLEANUP_OPTIONS"
                      :key="String(opt.hours)"
                      type="button"
                      :class="[
                        'flex cursor-pointer items-center justify-between rounded-sm px-2 py-1.5 text-left text-tiny transition-colors',
                        isCleanupSelected(room, opt.hours)
                          ? SELECTED_ROW_CLASSES
                          : 'text-muted hover:bg-hover hover:text-ink',
                      ]"
                      @click="selectCleanup(opt.hours)"
                    >
                      <span>{{ t(opt.labelKey) }}</span>
                      <UiSelectionMark v-if="isCleanupSelected(room, opt.hours)" />
                    </button>
                  </div>
                </div>
              </template>

              <template #right>
                <ThreadTargetPicker
                  :project-id="room.projectId"
                  :provider-id="room.providerId"
                  :model="room.model"
                  :members="room.members"
                  @select="onTargetSelect"
                />
                <MicrophoneButton
                  :state="voice.voice.state.value"
                  :elapsed-seconds="voice.voice.elapsedSeconds.value"
                  :needs-setup="voice.voice.needsSetup.value"
                  :no-signal="voice.voice.noSignal.value"
                  :error="voice.voice.error.value"
                  @toggle="void voice.toggleMicrophone()"
                  @setup-complete="void voice.toggleMicrophone()"
                  @dismiss-setup="voice.voice.needsSetup.value = false"
                />
                <button
                  type="button"
                  :disabled="!canSend"
                  :aria-label="t('team.composer.sendLabel')"
                  class="inline-flex size-7.5 cursor-pointer items-center justify-center rounded-full bg-ink text-bg transition-opacity hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-40"
                  @click="void composer.send()"
                >
                  <ArrowUp class="size-3.5" />
                </button>
              </template>

              <template #meta>
                <div class="flex items-center justify-between gap-2 px-1 text-tiny text-muted">
                  <ProjectContextPicker
                    :model-value="room.projectId"
                    allow-none
                    @update:model-value="setRoomProject"
                  />

                  <div class="flex items-center gap-1.5">
                    <GitRefPicker
                      v-model="selectedRef"
                      :project-id="room.projectId"
                    />
                    <RoomExecutionModePicker
                      v-model="executionMode"
                      :project-id="room.projectId"
                    />
                  </div>
                </div>
              </template>
            </ComposerCard>
          </div>
        </div>

        <EphemeralMessageList
          v-else
          :room-id="room.id"
          :messages="messages"
          :pending-turn="pendingTurn"
          :queued-messages="queuedMessages"
          :provider-label="providerLabel"
          :model="room.model"
          :project-id="room.projectId"
          :turn-error="turnError"
          :stopping="stopping"
          :search-query="searchQuery"
          @quote="quoteMessage"
          @graph="graphMsg = $event"
          @stop="void stopActiveTurn()"
          @remove-queued="ephemeral.removeQueuedMessage(room.id, $event)"
        />
      </div>

      <button
        v-if="!followingEnd && hasMessages"
        type="button"
        :class="JUMP_TO_END_BUTTON_CLASSES"
        :aria-label="t('team.jumpToLatest')"
        :title="t('team.jumpToLatest')"
        data-testid="ephemeral-jump-to-latest"
        @click="scrollToBottom('smooth', true)"
      >
        <UiIcon :path="JUMP_TO_END_ICON" :size="16" />
      </button>
    </div>

    <div
      v-if="!hasMessages && shellLayout.showActionBar && !overPrototype"
      :class="[
        'flex shrink-0 flex-col items-center bg-paper px-4 pt-1.5 transition-[padding-bottom] duration-220 ease-out motion-reduce:transition-none',
        hasSubActions ? 'pb-3' : 'pb-16 [@media(max-height:720px)]:pb-12',
      ]"
    >
      <ActionBar docked :room-id="room.id" />
    </div>

    <footer v-if="hasMessages" class="flex shrink-0 flex-col items-center gap-1.5 bg-paper px-4 pb-3 pt-1.5">
      <div class="flex w-full flex-col items-center gap-1.5">
        <ActionBar v-if="shellLayout.showActionBar && !overPrototype" docked :room-id="room.id" />
        <ComposerCard
          :card-class="pillClasses"
          @dragover.prevent="drop.onDragOver"
          @dragleave="drop.onDragLeave"
          @drop.prevent="drop.onDrop"
        >
          <template #menus>
            <MentionMenu
              v-if="menus.menuOpen.value && menus.menuKind.value === 'mention'"
              :id="menus.listboxId"
              :items="menus.mentionItems.value"
              :active-index="menus.highlightedIndex.value"
              :left="0"
              :class="MENU_CLASSES"
              @choose="menus.chooseMentionItem"
            />
            <TaskMentionMenu
              v-else-if="menus.menuOpen.value && menus.menuKind.value === 'task'"
              :id="menus.listboxId"
              :tasks="menus.taskMatches.value"
              :active-index="menus.highlightedIndex.value"
              :left="0"
              :class="MENU_CLASSES"
              @choose="menus.chooseMentionTask"
            />
            <CommandMenu
              v-else-if="menus.menuOpen.value && menus.menuKind.value === 'command'"
              :id="menus.listboxId"
              :commands="menus.commandMatches.value"
              :active-index="menus.highlightedIndex.value"
              :left="0"
              :class="MENU_CLASSES"
              @choose="menus.chooseCommand"
            />
            <FileMentionMenu
              v-else-if="fileTrigger.match.value !== null"
              :paths="fileTrigger.matches.value"
              @choose="fileTrigger.choose"
            />
          </template>

          <template #chips>
            <QuoteMention v-if="pendingQuote" :author="pendingQuote.author" :text="pendingQuote.text" @remove="pendingQuote = null" />
            <DropPreview
              v-if="drop.showDropTarget.value"
              :over="drop.isDragOver.value"
              :label="drop.draggingLabel.value"
              :icon="drop.draggingIcon.value"
            />
            <AttachmentChips
              v-if="inline.leading.value.length > 0 || attachments.saving.value"
              :attachments="inline.leading.value"
              :saving="attachments.saving.value"
              :transcribing-id="voice.transcribingId.value"
              @remove="attachments.remove($event)"
              @transcribe="void voice.transcribeAttachment($event)"
            />
          </template>

          <template #field>
            <div :class="FIELD_WRAP_CLASSES">
              <div ref="activeMirror" aria-hidden="true" :class="MIRROR_SHARED_CLASSES">
                <HighlightSegments
                  :segments="highlight"
                  :live-words="voice.voice.liveWords.value"
                  :space-before-live="voice.needsSpaceBeforeLive.value"
                  :preview-src-of="inline.previewSrcOf"
                  @expand="inline.expand"
                  @remove="inline.removeInline"
                />
              </div>
              <textarea
                ref="activeDraftInput"
                v-model="draft"
                rows="2"
                :spellcheck="!hasChips"
                :placeholder="voice.voice.liveWords.value.length > 0 ? '' : PLACEHOLDER"
                :class="expanded ? FIELD_EXPANDED_CLASSES : FIELD_COLLAPSED_CLASSES"
                @keydown="composer.onKeydown"
                @keydown.backspace="inline.onBackspace"
                @input="composer.syncCaret"
                @click="composer.syncCaret"
                @keyup="composer.syncCaret"
                @select="composer.syncCaret"
                @scroll="composer.syncCaret"
                @blur="menus.dismissMenu"
                @paste="inline.onPaste"
              />
            </div>
          </template>

          <template #left>
            <AttachFilesButton
              icon-class="size-4"
              :disabled="attachments.saving.value"
              @press="attachments.pickFiles()"
            />
            <ExpandEditorButton
              v-if="expanded"
              data-testid="ephemeral-composer-expand"
              @press="promptModalOpen = true"
            />
            <div class="relative flex items-center" @click.stop>
              <button
                type="button"
                :class="[
                  'inline-flex h-6.5 cursor-pointer items-center gap-1 rounded-full px-1.5 text-tiny transition-colors',
                  room.isTemporary
                    ? 'bg-accent-soft/70 text-ink font-medium'
                    : 'text-muted hover:bg-hover hover:text-ink',
                ]"
                :title="room.isTemporary ? `Auto-exclusão após ${activeTtlShort} inativo` : 'Definir como temporária'"
                aria-label="Auto-exclusão por inatividade"
                @click="ttlMenuOpen = !ttlMenuOpen"
              >
                <Clock class="size-3.5" />
                <span v-if="room.isTemporary" class="font-mono text-tiny">{{ activeTtlShort }}</span>
              </button>
              <div
                v-if="ttlMenuOpen"
                class="absolute bottom-full left-0 z-20 mb-1.5 flex w-40 flex-col rounded-md border border-line bg-surface p-1 shadow-paper"
              >
                <button
                  v-for="opt in CLEANUP_OPTIONS"
                  :key="String(opt.hours)"
                  type="button"
                  :class="[
                    'flex cursor-pointer items-center justify-between rounded-sm px-2 py-1.5 text-left text-tiny transition-colors',
                    isCleanupSelected(room, opt.hours)
                      ? SELECTED_ROW_CLASSES
                      : 'text-muted hover:bg-hover hover:text-ink',
                  ]"
                  @click="selectCleanup(opt.hours)"
                >
                  <span>{{ t(opt.labelKey) }}</span>
                  <UiSelectionMark v-if="isCleanupSelected(room, opt.hours)" />
                </button>
              </div>
            </div>
          </template>

          <template #right>
            <ThreadTargetPicker
              :project-id="room.projectId"
              :provider-id="room.providerId"
              :model="room.model"
              :members="room.members"
              @select="onTargetSelect"
            />
            <MicrophoneButton
              :state="voice.voice.state.value"
              :elapsed-seconds="voice.voice.elapsedSeconds.value"
              :needs-setup="voice.voice.needsSetup.value"
              :no-signal="voice.voice.noSignal.value"
              :error="voice.voice.error.value"
              @toggle="void voice.toggleMicrophone()"
              @setup-complete="void voice.toggleMicrophone()"
              @dismiss-setup="voice.voice.needsSetup.value = false"
            />
            <button
              type="button"
              :disabled="!canSend"
              :aria-label="t('team.composer.sendLabel')"
              class="inline-flex size-7 cursor-pointer items-center justify-center rounded-full bg-ink text-bg transition-opacity hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-40"
              @click="void composer.send()"
            >
              <ArrowUp class="size-3.5" />
            </button>
          </template>

          <template #meta>
            <div class="flex items-center justify-between gap-2 px-1 text-tiny text-muted">
              <ProjectContextPicker
                :model-value="room.projectId"
                allow-none
                @update:model-value="setRoomProject"
              />
              <div class="flex items-center gap-1.5">
                <GitRefPicker
                  v-model="selectedRef"
                  :project-id="room.projectId"
                />
                <RoomExecutionModePicker
                  v-model="executionMode"
                  :project-id="room.projectId"
                />
              </div>
            </div>
          </template>
        </ComposerCard>
      </div>
    </footer>

    <PromptEditorModal
      v-model:draft="draft"
      :open="promptModalOpen"
      @close="closePromptModal"
      @submit="submitFromModal"
    />

    <UiImageViewer
      :src="inline.expanded.value ? (inline.previews.value[inline.expanded.value.path] ?? null) : null"
      :alt="inline.expanded.value?.name ?? ''"
      @close="inline.expanded.value = null"
    />

    <ContextGraphModal
      v-if="graphMsg && room.projectId !== null"
      open
      :project-id="room.projectId"
      :title="t('team.message.graphTitle')"
      :query="graphMsg.text.slice(0, 160)"
      :context-text="graphMsg.text"
      :agent="graphMsg.fromAgent !== 'user' ? graphMsg.fromAgent : undefined"
      :meta-summary="`${roster.nameOf(graphMsg.fromAgent) || graphMsg.fromAgent} · ${room.title}`"
      @close="graphMsg = null"
    />
  </section>
</template>
