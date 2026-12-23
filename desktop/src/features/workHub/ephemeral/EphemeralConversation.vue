<script setup lang="ts">
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import { SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../../ui/pageLayout'
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowUp,
  Clock,
  Eraser,
  Hash,
  Loader2,
  MessageSquare,
  Pencil,
  X,
} from 'lucide-vue-next'
import ContextGraphModal from '../../memory/ContextGraphModal.vue'
import { pickAttachmentFiles } from '../../attachments/attachmentsApi'
import { type ExecutionMode } from '../../permissions/executionModes'
import { useExecutionMode } from '../../permissions/useExecutionMode'
import ProjectContextPicker from '../../projects/ProjectContextPicker.vue'
import { useProjects } from '../../projects/useProjects'
import { useComposerMenus } from '../../team/bar/useComposerMenus'
import CommandMenu from '../../team/CommandMenu.vue'
import AttachFilesButton from '../../team/composer/AttachFilesButton.vue'
import ComposerCard from '../../team/composer/ComposerCard.vue'
import HighlightSegments from '../../team/composer/HighlightSegments.vue'
import { findAgentMentions } from '../../team/agentMentions'
import { composerHighlightSegments, findTaskMentions } from '../../team/composerMentions'
import ActionBar from '../../team/ActionBar.vue'
import ExpandEditorButton from '../../team/bar/ExpandEditorButton.vue'
import { wantsExpandedComposer } from '../../team/bar/expandedDraft'
import PromptEditorModal from '../../team/bar/PromptEditorModal.vue'
import { useRoster } from '../../team/useRoster'
import EmptyFeedGuide from '../../team/conversation/EmptyFeedGuide.vue'
import { useBacklog } from '../../backlog/useBacklog'
import FileMentionMenu from '../../team/conversationComposer/FileMentionMenu.vue'
import { useFileTrigger } from '../../team/conversationComposer/useFileTrigger'
import MentionMenu from '../../team/MentionMenu.vue'
import TaskMentionMenu from '../../team/TaskMentionMenu.vue'
import { useComposerVoice } from '../../team/composer/useComposerVoice'
import MicrophoneButton from '../../transcription/MicrophoneButton.vue'
import type { EphemeralMessage, EphemeralRoom } from './ephemeralApi'
import EphemeralMessageList from './EphemeralMessageList.vue'
import type { PendingTurnTarget } from './ephemeralTurnState'
import { CLEANUP_OPTIONS, DEFAULT_CLEANUP_HOURS, isCleanupSelected } from './roomCleanup'
import GitRefPicker, { type SelectedGitRef } from './GitRefPicker.vue'
import RoomExecutionModePicker from './RoomExecutionModePicker.vue'
import ThreadTargetPicker from './ThreadTargetPicker.vue'
import { useWorkHub } from '../useWorkHub'
import { useEphemeral } from './useEphemeral'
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

const { t } = useI18n()
const projects = useProjects()
const backlog = useBacklog()
const roster = useRoster()
const ephemeral = useEphemeral()
const workHub = useWorkHub()
const executionModeStore = useExecutionMode()
const draft = ref('')
const emptyDraftInput = ref<HTMLTextAreaElement>()
const scrollContainer = ref<HTMLElement>()
const graphMsg = ref<EphemeralMessage | null>(null)
const editingTitle = ref(false)
const titleDraft = ref('')
const titleInput = ref<HTMLInputElement>()
const ttlMenuOpen = ref(false)
const selectedRef = ref<SelectedGitRef | null>(null)
const roomThreadKey = computed(() => `room:${props.room.id}`)
const executionMode = computed<ExecutionMode>({
  get: () => executionModeStore.modeForThread(roomThreadKey.value, props.room.projectId),
  set: (next) => executionModeStore.setForThread(roomThreadKey.value, next, props.room.projectId),
})
const attachedPaths = ref<string[]>([])
const emptyMirror = ref<HTMLElement>()
const activeMirror = ref<HTMLElement>()
const activeDraftInput = ref<HTMLTextAreaElement | null>(null)
const caret = ref(0)
const confirmed = ref<Set<string>>(new Set())
const pendingTurn = computed(() => ephemeral.pendingOf(props.room.id))
const sending = computed(() => pendingTurn.value !== undefined)
const turnError = computed(() => ephemeral.errorOf(props.room.id))
const locked = computed(() => sending.value)
const promptModalOpen = ref(false)
const expanded = computed(() => wantsExpandedComposer(draft.value))

const FIELD_WRAP_CLASSES = 'relative w-full min-w-0 overflow-hidden'
const FIELD_TEXT_CLASSES = 'font-sans text-body leading-5 [overflow-wrap:break-word]'
const FIELD_SHARED_CLASSES = `relative block field-sizing-content min-h-9 w-full min-w-0 resize-none border-0 bg-transparent ${FIELD_TEXT_CLASSES} ${HIDDEN_SCROLLBAR_CLASSES} text-transparent caret-ink outline-none placeholder:text-faint selection:bg-accent/25 selection:text-transparent`
const FIELD_COLLAPSED_CLASSES = `${FIELD_SHARED_CLASSES} max-h-36`
const FIELD_EXPANDED_CLASSES = `${FIELD_SHARED_CLASSES} max-h-56`
const MIRROR_SHARED_CLASSES = `pointer-events-none absolute inset-0 z-10 overflow-hidden whitespace-pre-wrap ${FIELD_TEXT_CLASSES}`

const highlightSegments = computed(() =>
  composerHighlightSegments(draft.value, {
    agents: findAgentMentions(draft.value, roster.agents).map(({ start, end, agent }) => ({ start, end, agent: agent.id })),
    tasks: findTaskMentions(draft.value, backlog.items),
    attachments: [],
  }),
)
const hasChips = computed(() => highlightSegments.value.some((segment) => segment.kind !== 'text'))

function currentInputEl(): HTMLTextAreaElement | null {
  return (messages.value.length === 0 ? emptyDraftInput.value : activeDraftInput.value) ?? null
}

function currentMirrorEl(): HTMLElement | null {
  return (messages.value.length === 0 ? emptyMirror.value : activeMirror.value) ?? null
}

function syncCaret(): void {
  const el = currentInputEl()
  caret.value = el?.selectionStart ?? draft.value.length
  const mirror = currentMirrorEl()
  if (mirror && el) {
    mirror.scrollTop = el.scrollTop
    mirror.scrollLeft = el.scrollLeft
  }
}

async function placeCaret(position: number): Promise<void> {
  await nextTick()
  const el = currentInputEl()
  el?.focus()
  el?.setSelectionRange(position, position)
  syncCaret()
}

const voice = useComposerVoice({ draft, caret, placeCaret })
const menus = useComposerMenus({ draft, caret, confirmed, locked, placeCaret })
const fileTrigger = useFileTrigger({ draft, caret, placeCaret, menuOpen: menus.menuOpen })

const PLACEHOLDER = computed(() => t('workHub.composerPlaceholder'))
const MENU_CLASSES = 'bottom-full mb-1.5'

function fileNameOf(path: string): string {
  const parts = path.replace(/\\/g, '/').split('/')
  return parts[parts.length - 1] || path
}

async function pickFiles(): Promise<void> {
  try {
    const picked = await pickAttachmentFiles()
    if (picked.length > 0) {
      const merged = new Set([...attachedPaths.value, ...picked])
      attachedPaths.value = Array.from(merged)
    }
  } catch {
    // usuário cancelou o diálogo
  }
}

function removeAttachment(path: string): void {
  attachedPaths.value = attachedPaths.value.filter((p) => p !== path)
}

function quoteMessage(msg: EphemeralMessage): void {
  const author = msg.fromAgent === 'user' ? t('workHub.you') : (roster.nameOf(msg.fromAgent) || msg.fromAgent)
  const quoted = msg.text
    .trim()
    .split('\n')
    .slice(0, 8)
    .map((line) => `> ${line}`)
    .join('\n')
  const block = `> **${author}:**\n${quoted}\n\n`
  draft.value = draft.value ? `${draft.value}\n\n${block}` : block
  void placeCaret(draft.value.length)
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

const messages = computed(() => ephemeral.displayMessagesOf(props.room.id))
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

function resolvePendingTarget(): PendingTurnTarget {
  const member = props.room.members[0]
  const targetAgentId = member?.agentId || props.room.providerId || 'claude'
  const targetAgentName =
    member?.agentName || roster.nameOf(targetAgentId) || providerLabel.value
  return {
    targetAgentId,
    targetAgentName,
    providerId: props.room.providerId,
    model: props.room.model,
  }
}

function scrollToBottom(behavior: ScrollBehavior = 'smooth'): void {
  void nextTick(() => {
    const el = scrollContainer.value
    if (!el) return
    el.scrollTo({ top: el.scrollHeight, behavior })
  })
}

watch(
  () => props.room.id,
  (id) => {
    ttlMenuOpen.value = false
    void ephemeral.loadMessages(id).then(() => scrollToBottom('auto'))
  },
  { immediate: true },
)

watch(
  [
    () => messages.value.length,
    () => pendingTurn.value?.phase,
    () => pendingTurn.value?.activity?.tools.length,
    () => turnError.value,
  ],
  () => scrollToBottom('smooth'),
)

function closePromptModal(): void {
  promptModalOpen.value = false
  void placeCaret(draft.value.length)
}

function submitFromModal(): void {
  promptModalOpen.value = false
  void send()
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
  void nextTick(() => {
    emptyDraftInput.value?.focus()
    emptyDraftInput.value?.setSelectionRange(prompt.length, prompt.length)
  })
}

async function send(): Promise<void> {
  const rawText = draft.value.trim()
  const files = attachedPaths.value
  if ((!rawText && files.length === 0) || sending.value) return
  if (rawText === '/clear' && files.length === 0) {
    draft.value = ''
    await clearConversation()
    return
  }
  const text =
    files.length > 0
      ? `${rawText}${rawText ? '\n\n' : ''}Arquivos anexados:\n${files.map((p) => `- ${p}`).join('\n')}`
      : rawText
  const initialRoomId = props.room.id
  const target = resolvePendingTarget()
  // Exibe a mensagem do usuário e o estado de resposta do agente de imediato.
  ephemeral.startPendingTurn(initialRoomId, text, target)
  draft.value = ''
  attachedPaths.value = []
  scrollToBottom('smooth')
  try {
    const previousThreadKey = roomThreadKey.value
    const chosenMode = executionMode.value
    const roomId = await workHub.persistRoom(props.room)
    if (roomId !== initialRoomId) {
      ephemeral.transferPendingTurn(initialRoomId, roomId)
      executionModeStore.transferThreadMode(previousThreadKey, `room:${roomId}`)
    }
    await ephemeral.sendTurn(
      roomId,
      text,
      {
        cwdOverride: selectedRef.value?.path ?? null,
        executionMode: chosenMode,
      },
      target,
    )
  } catch (e) {
    ephemeral.clearPendingTurn(initialRoomId)
    ephemeral.setError(props.room.id, String(e))
  }
}

function onKeydown(event: KeyboardEvent): void {
  if (menus.menuOpen.value) {
    menus.onKeydown(event)
    if (event.defaultPrevented) return
  }
  if (event.key === 'Enter' && !event.shiftKey) {
    event.preventDefault()
    void send()
  }
}
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col overflow-hidden bg-paper" @click="ttlMenuOpen = false">
    <div
      v-if="messages.length > 0"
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

    <div ref="scrollContainer" class="flex min-h-0 flex-1 flex-col overflow-y-auto px-4 py-4">
      <div
        v-if="messages.length === 0"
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

          <ComposerCard>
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
              <div v-if="attachedPaths.length > 0" class="flex flex-wrap gap-1.5">
                <span
                  v-for="filePath in attachedPaths"
                  :key="filePath"
                  class="inline-flex items-center gap-1 rounded-sm bg-surface-2 px-1.5 py-0.5 text-tiny text-ink"
                >
                  <span class="max-w-44 truncate">{{ fileNameOf(filePath) }}</span>
                  <button
                    type="button"
                    aria-label="Remover anexo"
                    class="cursor-pointer text-muted hover:text-ink"
                    @click="removeAttachment(filePath)"
                  >
                    <X class="size-3" />
                  </button>
                </span>
              </div>
            </template>

            <template #field>
              <div :class="FIELD_WRAP_CLASSES">
                <div ref="emptyMirror" aria-hidden="true" :class="MIRROR_SHARED_CLASSES">
                  <HighlightSegments
                    :segments="highlightSegments"
                    :live-words="voice.voice.liveWords.value"
                    :space-before-live="voice.needsSpaceBeforeLive.value"
                    :preview-src-of="() => null"
                  />
                </div>
                <textarea
                  ref="emptyDraftInput"
                  v-model="draft"
                  rows="2"
                  :disabled="sending"
                  :spellcheck="!hasChips"
                  :placeholder="voice.voice.liveWords.value.length > 0 ? '' : PLACEHOLDER"
                  :class="expanded ? FIELD_EXPANDED_CLASSES : FIELD_COLLAPSED_CLASSES"
                  @keydown="onKeydown"
                  @input="syncCaret"
                  @click="syncCaret"
                  @keyup="syncCaret"
                  @select="syncCaret"
                  @scroll="syncCaret"
                  @blur="menus.dismissMenu"
                />
              </div>
            </template>

            <template #left>
              <AttachFilesButton
                icon-class="size-4"
                :disabled="sending"
                @press="void pickFiles()"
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
                :error="voice.voice.error.value"
                :disabled="sending"
                @toggle="void voice.toggleMicrophone()"
                @setup-complete="void voice.toggleMicrophone()"
                @dismiss-setup="voice.voice.needsSetup.value = false"
              />
              <button
                type="button"
                :disabled="(!draft.trim() && attachedPaths.length === 0) || sending"
                aria-label="Enviar"
                class="inline-flex size-7.5 cursor-pointer items-center justify-center rounded-full bg-ink text-bg transition-opacity hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-40"
                @click="send"
              >
                <Loader2 v-if="sending" class="size-3.5 animate-spin" />
                <ArrowUp v-else class="size-3.5" />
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
                    :thread-key="roomThreadKey"
                  />
                </div>
              </div>
            </template>
          </ComposerCard>
        </div>
      </div>

      <EphemeralMessageList
        v-else
        :messages="messages"
        :pending-turn="pendingTurn"
        :provider-label="providerLabel"
        :model="room.model"
        :project-id="room.projectId"
        :turn-error="turnError"
        @quote="quoteMessage"
        @graph="graphMsg = $event"
      />
    </div>

    <footer v-if="messages.length > 0" class="flex shrink-0 flex-col items-center gap-1.5 bg-paper px-4 pb-3 pt-1.5">
      <div class="flex w-full flex-col items-center gap-1.5">
        <ActionBar docked />
        <ComposerCard>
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
            <div v-if="attachedPaths.length > 0" class="flex flex-wrap gap-1.5">
              <span
                v-for="filePath in attachedPaths"
                :key="filePath"
                class="inline-flex items-center gap-1 rounded-sm bg-surface-2 px-1.5 py-0.5 text-tiny text-ink"
              >
                <span class="max-w-44 truncate">{{ fileNameOf(filePath) }}</span>
                <button
                  type="button"
                  aria-label="Remover anexo"
                  class="cursor-pointer text-muted hover:text-ink"
                  @click="removeAttachment(filePath)"
                >
                  <X class="size-3" />
                </button>
              </span>
            </div>
          </template>

          <template #field>
            <div :class="FIELD_WRAP_CLASSES">
              <div ref="activeMirror" aria-hidden="true" :class="MIRROR_SHARED_CLASSES">
                <HighlightSegments
                  :segments="highlightSegments"
                  :live-words="voice.voice.liveWords.value"
                  :space-before-live="voice.needsSpaceBeforeLive.value"
                  :preview-src-of="() => null"
                />
              </div>
              <textarea
                ref="activeDraftInput"
                v-model="draft"
                rows="2"
                :disabled="sending"
                :spellcheck="!hasChips"
                :placeholder="voice.voice.liveWords.value.length > 0 ? '' : PLACEHOLDER"
                :class="expanded ? FIELD_EXPANDED_CLASSES : FIELD_COLLAPSED_CLASSES"
                @keydown="onKeydown"
                @input="syncCaret"
                @click="syncCaret"
                @keyup="syncCaret"
                @select="syncCaret"
                @scroll="syncCaret"
                @blur="menus.dismissMenu"
              />
            </div>
          </template>

          <template #left>
            <AttachFilesButton
              icon-class="size-4"
              :disabled="sending"
              @press="void pickFiles()"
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
              :error="voice.voice.error.value"
              :disabled="sending"
              @toggle="void voice.toggleMicrophone()"
              @setup-complete="void voice.toggleMicrophone()"
              @dismiss-setup="voice.voice.needsSetup.value = false"
            />
            <button
              type="button"
              :disabled="(!draft.trim() && attachedPaths.length === 0) || sending"
              aria-label="Enviar"
              class="inline-flex size-7 cursor-pointer items-center justify-center rounded-full bg-ink text-bg transition-opacity hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-40"
              @click="send"
            >
              <Loader2 v-if="sending" class="size-3.5 animate-spin" />
              <ArrowUp v-else class="size-3.5" />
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
                  :thread-key="roomThreadKey"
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
