<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import UiButton from '../../ui/UiButton.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useNavigation } from '../../shell/useNavigation'
import UiIcon from '../../ui/UiIcon.vue'
import { fileBasename, fileIconSpec, splitFileName } from '../workspaceTree/filePresentation'
import { useWorkspaceTree } from '../workspaceTree/useWorkspaceTree'
import { useProjects } from '../projects/useProjects'
import AgentPicker from '../agents/AgentPicker.vue'
import AgentPortrait from './AgentPortrait.vue'
import AttachmentChips from '../attachments/AttachmentChips.vue'
import InlineAttachmentChip from '../attachments/InlineAttachmentChip.vue'
import { listenFileDropEvents } from '../attachments/attachmentsApi'
import UiImageViewer from '../../ui/UiImageViewer.vue'
import { useAttachmentPreviews } from '../attachments/useAttachmentPreviews'
import {
  insertAttachmentMarkers,
  removeAttachmentMarker,
  unplacedAttachments,
} from '../attachments/useComposerAttachments'
import CommandMenu from './CommandMenu.vue'
import MentionMenu from './MentionMenu.vue'
import TaskMentionMenu from './TaskMentionMenu.vue'
import VokiaDecisionBadge from './VokiaDecisionBadge.vue'
import { useBacklog } from '../backlog/useBacklog'
import { useTriage } from '../backlog/useTriage'
import { sortTriageItems } from '../backlog/triageOrder'
import { useRunItem } from '../backlog/useRunItem'
import { isUnassigned } from '../backlog/backlogTypes'
import { useChannels } from '../channels/useChannels'
import { agentName } from './agents'
import { findAgentMentions } from './agentMentions'
import { useComposerMenus } from './bar/useComposerMenus'
import { useComposerSubmit } from './bar/useComposerSubmit'
import ExpandEditorButton from './bar/ExpandEditorButton.vue'
import PromptEditorModal from './bar/PromptEditorModal.vue'
import { wantsExpandedComposer } from './bar/expandedDraft'
import {
  composerHighlightSegments,
  findAttachmentMentions,
  findFileMentions,
  findTaskMentions,
  MENTION_TRIGGER,
  mentionSpans,
} from './composerMentions'
import type { Agent } from './events'
import { useThreads } from './useThreads'
import { screenPlaceholder } from './screenRecipient'
import { COMMAND_TRIGGER, SLASH_COMMANDS } from './slashCommands'
import { useConnection } from './useConnection'
import { useFeed } from './useFeed'
import { useRequests } from './useRequests'
import { useRoster } from './useRoster'
import MicrophoneButton from '../transcription/MicrophoneButton.vue'
import DictationWordStream from '../transcription/DictationWordStream.vue'
import { getWhisperStatus, transcribeAudio } from '../transcription/transcriptionApi'
import { insertDictationText, useVoiceRecorder } from '../transcription/useVoiceRecorder'
import type { Attachment } from '../attachments/attachmentsApi'

const FOOTER_CLASSES = 'flex shrink-0 flex-col gap-1.5 border-t border-line bg-paper px-4 py-2.5'
// Mesma pílula da ActionBar: o clipe e o @ moram dentro dela, à esquerda, e o campo não tem borda própria.
// Raio fixo em vez de rounded-full: com o campo crescendo em linhas, o raio "full" acompanharia a altura e cortaria o texto nos cantos.
const PILL_BASE_CLASSES = 'flex min-h-8.5 min-w-0 flex-1 bg-surface-2 focus-within:outline-2 focus-within:outline-solid focus-within:outline-ink'
const PILL_CLASSES = `${PILL_BASE_CLASSES} items-center rounded-[17px] pl-1.5`
const PILL_EXPANDED_CLASSES = `${PILL_BASE_CLASSES} flex-wrap items-center gap-y-1 rounded-[20px] px-1.5 py-1.5`
const FIELD_WRAP_CLASSES = 'relative min-w-0 flex-1 overflow-hidden'
const FIELD_WRAP_EXPANDED_CLASSES = 'relative order-first min-w-0 basis-full overflow-hidden'
const FIELD_TEXT_CLASSES = 'py-1.5 pl-2 pr-3.5 font-sans text-label leading-5 [overflow-wrap:break-word]'
const FIELD_BASE_CLASSES = `relative block field-sizing-content min-h-8 w-full min-w-0 resize-none border-0 bg-transparent ${FIELD_TEXT_CLASSES} ${HIDDEN_SCROLLBAR_CLASSES} text-transparent caret-ink outline-none placeholder:text-muted selection:bg-accent/25 selection:text-transparent`
const FIELD_CLASSES = `${FIELD_BASE_CLASSES} max-h-28`
const FIELD_EXPANDED_CLASSES = `${FIELD_BASE_CLASSES} max-h-44`
const AT_ICON_SIZE = 12
const ICON_SIZE_CLASSES = 'size-4 shrink-0'
const ATTACH_CLASSES = 'size-6.5 shrink-0 px-0! text-muted hover:text-ink'
const SEND_CLASSES = 'size-9 shrink-0 rounded-full px-0!'
const CHIP_CLASSES = `cursor-pointer rounded-sm border border-line px-2 py-0.5 font-mono text-meta text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`

// Só o que tem texto pronto para o agente: /pausar e /lembrar ainda não existem e /setup não é de conversa.
const chips = SLASH_COMMANDS.filter((command) => command.enabled && command.id !== 'setup')

const { t } = useI18n()
const connection = useConnection()
const feed = useFeed()
const requests = useRequests()
const roster = useRoster()
const backlog = useBacklog()
const triage = useTriage()
const channels = useChannels()
const threads = useThreads()
const navigation = useNavigation()
const { draft, confirmed, submit, attachments, isThreadDone } = useComposerSubmit('conversation')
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
      const el = field.value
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
      const el = field.value
      if (el) {
        el.focus()
        el.setSelectionRange(nextCaret, nextCaret)
      }
    })
  }
}
const workspaceTree = useWorkspaceTree()
const projects = useProjects()
const dragOverFile = ref(false)
const isDragOver = computed(() => !isThreadDone.value && (dragOverFile.value || workspaceTree.dragOverComposer))
const showDropTarget = computed(() => !isThreadDone.value && (dragOverFile.value || workspaceTree.draggingFilePath !== null))

function insertWorkspaceFileMention(absolutePath: string, relativePath?: string): void {
  const normPath = absolutePath.replace(/\\/g, '/')
  const normRoot = projects.selected?.path ? projects.selected.path.replace(/\\/g, '/').replace(/\/$/, '') : ''
  const rel =
    relativePath?.replace(/\\/g, '/') ||
    (normRoot && normPath.startsWith(`${normRoot}/`) ? normPath.slice(normRoot.length + 1) : normPath)
  const label = fileBasename(rel)
  const token = `[${label}](file://${rel})`
  const { nextDraft, nextCaret } = insertDictationText(draft.value, caret.value, token)
  draft.value = nextDraft
  caret.value = nextCaret
  void nextTick(() => {
    const el = field.value
    if (el) {
      el.focus()
      el.setSelectionRange(nextCaret, nextCaret)
    }
  })
}

let unregisterDropHandler: (() => void) | null = null
let stopNativeFileDrops: (() => void) | undefined
let composerUnmounted = false
onMounted(() => {
  unregisterDropHandler = workspaceTree.registerComposerDropHandler(async (absolutePath) => {
    if (isThreadDone.value) return
    insertWorkspaceFileMention(absolutePath)
  })
  void listenFileDropEvents({
    onHover(over) {
      if (!isThreadDone.value) dragOverFile.value = over
    },
    onDrop(paths) {
      dragOverFile.value = false
      if (!isThreadDone.value && paths.length > 0) {
        void attachments.addPaths(paths)
      }
    },
  })
    .then((stop) => {
      if (composerUnmounted) {
        stop()
      } else {
        stopNativeFileDrops = stop
      }
    })
    .catch(() => {})
})
onUnmounted(() => {
  composerUnmounted = true
  stopNativeFileDrops?.()
  stopNativeFileDrops = undefined
  unregisterDropHandler?.()
  unregisterDropHandler = null
})
const draggingLabel = computed(() =>
  workspaceTree.draggingFilePath ? fileBasename(workspaceTree.draggingFilePath) : null,
)
const draggingIcon = computed(() =>
  workspaceTree.draggingFilePath ? fileIconSpec(workspaceTree.draggingFilePath) : null,
)

const fileTriggerMatch = computed<{ start: number; query: string } | null>(() => {
  if (!workspaceTree.available || menuOpen.value) return null
  const before = draft.value.slice(0, caret.value)
  const match = /(?:^|\s)\.\/([^\s]*)$/.exec(before)
  if (!match) return null
  const query = match[1] ?? ''
  return { start: match.index + match[0].length - query.length - 2, query }
})

const fileTriggerMatches = computed<string[]>(() => {
  const trigger = fileTriggerMatch.value
  if (!trigger) return []
  if (Object.keys(workspaceTree.childrenByDir).length === 0) {
    void workspaceTree.loadDir('')
  }
  const seen = new Set<string>()
  const all: string[] = []
  const push = (rel: string) => {
    if (!rel || seen.has(rel)) return
    seen.add(rel)
    all.push(rel)
  }
  for (const p of workspaceTree.openFiles) push(p)
  for (const g of workspaceTree.gitEntries) push(g.path)
  for (const entries of Object.values(workspaceTree.childrenByDir)) {
    for (const entry of entries) {
      if (!entry.isDir) push(entry.relativePath)
    }
  }
  const q = trigger.query.trim().toLowerCase()
  const filtered = q ? all.filter((p) => p.toLowerCase().includes(q)) : all
  return filtered.slice(0, 8)
})

function chooseFileMention(relativePath: string): void {
  const trigger = fileTriggerMatch.value
  if (!trigger) return
  const before = draft.value.slice(0, trigger.start)
  const after = draft.value.slice(caret.value)
  const token = `\`${relativePath}\` `
  draft.value = `${before}${token}${after}`
  const nextCaret = before.length + token.length
  caret.value = nextCaret
  void nextTick(() => {
    const el = field.value
    if (el) {
      el.focus()
      el.setSelectionRange(nextCaret, nextCaret)
    }
  })
}

function isFileDrag(event: DragEvent): boolean {
  const types = event.dataTransfer?.types
  if (!types) return false
  return types.includes('application/x-vokia-file') || types.includes('Files')
}

function onComposerDragOver(event: DragEvent): void {
  if (!isFileDrag(event) || isThreadDone.value) return
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy'
  dragOverFile.value = true
}

function onComposerDragLeave(event: DragEvent): void {
  const current = event.currentTarget as HTMLElement | null
  const related = event.relatedTarget as Node | null
  if (current && related && current.contains(related)) return
  dragOverFile.value = false
}

async function onComposerDrop(event: DragEvent): Promise<void> {
  dragOverFile.value = false
  workspaceTree.setDraggingFile(null)
  if (isThreadDone.value || !event.dataTransfer) return
  const vokiaPayload = event.dataTransfer.getData('application/x-vokia-file')
  if (vokiaPayload) {
    try {
      const parsed = JSON.parse(vokiaPayload) as { absolutePath?: string; relativePath?: string }
      if (parsed.absolutePath) {
        insertWorkspaceFileMention(parsed.absolutePath, parsed.relativePath)
        return
      }
    } catch {
      // Ignora payload malformado.
    }
  }
  if (event.dataTransfer.files.length > 0) {
    await attachments.addFiles([...event.dataTransfer.files])
  }
}
const field = ref<HTMLTextAreaElement>()
const mirror = ref<HTMLElement>()
const caret = ref(0)
const agentPickerOpen = ref(false)
const promptModalOpen = ref(false)
const expanded = computed(() => wantsExpandedComposer(draft.value))
const locked = computed(() => connection.checking || isThreadDone.value)

const {
  menuKind,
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

const { previews: attachmentPreviews, expanded: expandedAttachment } = useAttachmentPreviews(
  () => attachments.attachments.value,
)
const leadingAttachments = computed(() => unplacedAttachments(draft.value, attachments.attachments.value))

function previewSrcOf(id: string): string | null {
  const path = attachments.attachments.value.find((a) => a.id === id)?.path
  return path ? (attachmentPreviews.value[path] ?? null) : null
}

function expandInlineAttachment(id: string): void {
  expandedAttachment.value = attachments.attachments.value.find((item) => item.id === id) ?? null
}

function removeInlineAttachment(id: string, name: string): void {
  draft.value = removeAttachmentMarker(draft.value, name)
  void attachments.remove(id)
}

const spans = computed(() => mentionSpans(draft.value, confirmed.value))
const highlightSegments = computed(() =>
  composerHighlightSegments(
    draft.value,
    findAgentMentions(draft.value, roster.agents).map(({ start, end, agent }) => ({ start, end, agent: agent.id })),
    findTaskMentions(draft.value, backlog.items),
    findAttachmentMentions(draft.value, attachments.attachments.value),
    findFileMentions(draft.value),
  ),
)
const scrollTop = ref(0)
const scrollLeft = ref(0)
const selectedMentionRecipient = computed<Agent | null>(() => spans.value[0]?.agent ?? null)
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

watch(draft, (text) => {
  const present = new Set(
    findAgentMentions(text, roster.agents).map((mention) => mention.agent.id),
  )
  const sameSize = present.size === confirmed.value.size
  const sameAll = sameSize && [...present].every((id) => confirmed.value.has(id))
  if (!sameAll) {
    confirmed.value = present
  }
})

function syncCaret(): void {
  caret.value = field.value?.selectionStart ?? draft.value.length
  const nextTop = field.value?.scrollTop ?? 0
  const nextLeft = field.value?.scrollLeft ?? 0
  scrollTop.value = nextTop
  scrollLeft.value = nextLeft
  if (mirror.value) {
    mirror.value.scrollTop = nextTop
    mirror.value.scrollLeft = nextLeft
  }
}

async function placeCaret(position: number): Promise<void> {
  await nextTick()
  field.value?.focus()
  field.value?.setSelectionRange(position, position)
  syncCaret()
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

function onPickRecipient(agentId: Agent | null): void {
  if (!agentId) return
  void nextTick(() => selectRecipient(agentId))
}

const triageItems = computed(() =>
  sortTriageItems(
    backlog.items.filter((item) => backlog.triagingIds.has(item.id)),
    feed.feed,
  ),
)
const selectedTriageItem = computed(() => {
  if (feed.screen.kind !== 'triage') return null
  return (
    triageItems.value.find((item) => item.id === triage.selectedTriageId) ??
    triageItems.value.at(-1) ??
    null
  )
})
const triageTarget = computed(() => {
  const item = selectedTriageItem.value
  if (!item) return null
  return {
    itemId: item.id,
    agent: isUnassigned(item) ? null : item.who,
    label: item.publicId ?? item.id,
  }
})

const rosterOrder = computed(() => roster.agents.map((profile) => profile.id))
const activeThread = computed(() => (feed.screen.kind === 'thread' ? threads.find(feed.screen.itemId) : undefined))
const taskCommandMatch = computed(() => {
  const m = /^\/(triar|iniciar)(?:\s+(.*))?$/i.exec(draft.value.trimStart())
  if (!m) return null
  const cmd = m[1].toLowerCase() as 'triar' | 'iniciar'
  const query = (m[2] ?? '').trim().toLowerCase()
  const targetColumn = cmd === 'triar' ? 'Backlog' : 'Ready'
  const items = backlog.items.filter(
    (item) =>
      item.column === targetColumn &&
      (query === '' || item.title.toLowerCase().includes(query) || item.id.toLowerCase().includes(query)),
  )
  return { cmd, items }
})

async function selectTaskForCommand(itemId: string): Promise<void> {
  const cmd = taskCommandMatch.value?.cmd
  draft.value = ''
  const item = backlog.items.find((i) => i.id === itemId)
  if (!item) return
  if (cmd === 'triar') {
    if (isUnassigned(item)) {
      await useTriage().requestTriage(item)
      feed.notify(t('team.composer.triageStarted', { id: item.id, title: item.title }))
      navigation.openTriage(item.id)
      return
    }
  } else if (cmd === 'iniciar') {
    const runItem = useRunItem()
    if (runItem.canRun(item.id)) {
      await runItem.run(item.id)
      feed.notify(t('team.composer.runStarted', { id: item.id, title: item.title }))
      return
    }
  }
  backlog.open(itemId)
}

const placeholder = computed(() =>
  isThreadDone.value
    ? t('team.composer.threadCompletedPlaceholder')
    : screenPlaceholder(
        navigation.page,
        feed.screen,
        agentName,
        channels.channels,
        rosterOrder.value,
        activeThread.value?.title,
        triageTarget.value,
        threads.screenAssignee,
      ) ?? t('team.composer.fallbackPlaceholder'),
)
const hasContent = computed(() => draft.value.trim() !== '' || attachments.attachments.value.length > 0)
const canSend = computed(() => hasContent.value && !connection.checking && !attachments.saving.value && !isThreadDone.value)

function onFieldKeydown(event: KeyboardEvent): void {
  if (menuOpen.value && !taskCommandMatch.value) {
    onKeydown(event)
    if (event.defaultPrevented) return
  }
  if (event.key === 'Enter') {
    onEnter(event)
  }
}

// Enter envia, Shift+Enter quebra a linha; durante a composição de acento o Enter confirma a letra, não envia.
function onEnter(event: KeyboardEvent): void {
  if (event.isComposing || event.shiftKey) return
  event.preventDefault()
  void submit()
}

function onBackspace(event: KeyboardEvent): void {
  const input = field.value
  if (!input || input.selectionStart !== 0 || input.selectionEnd !== 0) return
  const last = attachments.attachments.value.at(-1)
  if (!last) return
  event.preventDefault()
  attachments.remove(last.id)
}

// Só intercepta quando há arquivo (ex.: print ou arquivo copiado); colar texto segue o caminho padrão do campo.
async function onPaste(event: ClipboardEvent): Promise<void> {
  if (isThreadDone.value) return
  const directFiles = Array.from(event.clipboardData?.files ?? [])
  const itemFiles = Array.from(event.clipboardData?.items ?? [])
    .filter((item) => item.kind === 'file')
    .map((item) => item.getAsFile())
    .filter((file): file is File => file !== null)
  const files = directFiles.length > 0 ? directFiles : itemFiles
  if (files.length === 0) return
  event.preventDefault()
  const start = field.value?.selectionStart ?? draft.value.length
  const end = field.value?.selectionEnd ?? start
  const saved = await attachments.addFiles(files)
  if (saved.length === 0) return
  const next = insertAttachmentMarkers(draft.value, start, end, saved)
  draft.value = next.text
  await placeCaret(next.caret)
}

function closePromptModal(): void {
  promptModalOpen.value = false
  void placeCaret(draft.value.length)
}

function submitFromModal(): void {
  promptModalOpen.value = false
  void submit()
}

async function useChip(id: string): Promise<void> {
  draft.value = `${COMMAND_TRIGGER}${id} `
  await placeCaret(draft.value.length)
}
</script>

<template>
  <div :class="FOOTER_CLASSES" data-testid="conversation-composer">
    <slot name="top" />
    <VokiaDecisionBadge :text="draft" />
    <div
      v-if="requests.pendingQuote"
      class="flex items-center gap-2 rounded-sm border border-line bg-surface-2 px-2.5 py-1 text-tiny text-ink"
      data-testid="conversation-quote-preview"
    >
      <span class="shrink-0 font-semibold">{{ t('team.composer.quoting', { author: requests.pendingQuote.author }) }}</span>
      <span class="min-w-0 flex-1 truncate text-muted">{{ requests.pendingQuote.text }}</span>
      <button
        type="button"
        class="shrink-0 cursor-pointer rounded-sm px-1 text-muted hover:bg-hover hover:text-ink"
        :aria-label="t('team.composer.removeQuote')"
        @click="requests.clearPendingQuote()"
      >
        ×
      </button>
    </div>
    <div v-if="!isThreadDone" role="group" :aria-label="t('team.composer.commandsLabel')" class="flex flex-wrap items-center gap-1.5">
      <button
        v-for="command in chips"
        :key="command.id"
        type="button"
        :class="CHIP_CLASSES"
        :title="command.description"
        @click="useChip(command.id)"
      >
        {{ COMMAND_TRIGGER }}{{ command.id }}
      </button>
    </div>
    <div v-if="feed.screen.kind === 'triage' && triageItems.length > 0" class="flex items-center gap-2 text-tiny text-muted">
      <span class="shrink-0 font-medium">{{ t('team.composer.triageLabel') }}</span>
      <select
        :value="selectedTriageItem?.id ?? ''"
        class="h-6 max-w-xs cursor-pointer rounded-sm border border-line bg-surface px-1.5 text-tiny text-ink focus:border-ink focus:outline-none"
        :aria-label="t('team.composer.selectTriage')"
        data-testid="triage-target-select"
        @change="triage.selectedTriageId = ($event.target as HTMLSelectElement).value"
      >
        <option v-for="item in triageItems" :key="item.id" :value="item.id">
          {{ item.publicId ?? item.id }} · {{ item.title }}
        </option>
      </select>
    </div>
    <div class="relative flex items-end gap-2">
      <MentionMenu
        v-if="menuOpen && menuKind === 'mention'"
        :id="listboxId"
        :items="mentionItems"
        :active-index="highlightedIndex"
        :left="0"
        class="bottom-full mb-1.5"
        @choose="chooseMentionItem"
      />
      <TaskMentionMenu
        v-else-if="menuOpen && menuKind === 'task'"
        :id="listboxId"
        :tasks="taskMatches"
        :active-index="highlightedIndex"
        :left="0"
        class="bottom-full mb-1.5"
        @choose="chooseMentionTask"
      />
      <CommandMenu
        v-else-if="!taskCommandMatch && menuOpen && menuKind === 'command'"
        :id="listboxId"
        :commands="commandMatches"
        :active-index="highlightedIndex"
        :left="0"
        class="bottom-full mb-1.5"
        @choose="chooseCommand"
      />
      <div
        v-else-if="fileTriggerMatch !== null"
        role="listbox"
        data-testid="composer-file-mention-menu"
        class="absolute bottom-full left-0 z-40 mb-1.5 flex w-72 max-w-full flex-col gap-0.5 rounded-md border border-line bg-surface p-1.5 shadow-paper"
      >
        <p class="px-2 py-0.5 text-[11px] font-semibold uppercase tracking-wide text-faint">
          {{ t('team.composer.fileMentionTitle') }}
        </p>
        <p v-if="fileTriggerMatches.length === 0" class="px-2 py-1.5 text-tiny text-muted">
          {{ t('team.composer.fileMentionEmpty') }}
        </p>
        <button
          v-for="path in fileTriggerMatches"
          :key="path"
          type="button"
          role="option"
          class="flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1 text-left text-small text-ink transition-colors hover:bg-hover"
          @mousedown.prevent="chooseFileMention(path)"
        >
          <UiIcon :path="fileIconSpec(path).path" :size="13" :class="['shrink-0', fileIconSpec(path).colorClass]" />
          <span class="flex min-w-0 flex-1 items-baseline font-mono text-[12px]">
            <span class="min-w-0 truncate">{{ splitFileName(path).stem }}</span>
            <span v-if="splitFileName(path).ext" class="shrink-0">{{ splitFileName(path).ext }}</span>
          </span>
        </button>
      </div>
      <ul
        v-if="taskCommandMatch && taskCommandMatch.items.length > 0"
        role="listbox"
        :aria-label="t('team.composer.selectTask')"
        class="absolute bottom-full left-0 z-30 mb-1.5 max-h-56 w-80 max-w-full overflow-y-auto rounded-md border border-line bg-surface p-1 shadow-paper"
      >
        <li v-for="item in taskCommandMatch.items" :key="item.id">
          <button
            type="button"
            class="flex w-full cursor-pointer items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-caption text-ink hover:bg-hover"
            @click="selectTaskForCommand(item.id)"
          >
            <span class="shrink-0 font-mono text-meta text-muted">{{ item.id }}</span>
            <span class="min-w-0 truncate">{{ item.title }}</span>
          </button>
        </li>
      </ul>
      <div
        data-composer-drop-zone
        :class="[
          'relative transition-all',
          expanded ? PILL_EXPANDED_CLASSES : PILL_CLASSES,
          isDragOver
            ? 'border-dashed border-ink-pen bg-accent-soft/35 ring-2 ring-ink-pen/30'
            : showDropTarget
              ? 'border-dashed border-accent/60 bg-accent-soft/15'
              : '',
        ]"
        @dragover.prevent="onComposerDragOver"
        @dragleave="onComposerDragLeave"
        @drop.prevent="onComposerDrop"
      >
        <div
          v-if="showDropTarget"
          data-testid="composer-drop-preview"
          class="pointer-events-none absolute -top-9 left-3 z-20 inline-flex items-center gap-1.5 rounded-md border border-dashed border-ink-pen bg-surface px-2.5 py-1 text-tiny font-medium text-ink shadow-paper"
        >
          <UiIcon
            v-if="draggingIcon"
            :path="draggingIcon.path"
            :size="13"
            :class="['shrink-0', draggingIcon.colorClass]"
          />
          <span>{{ isDragOver ? t('team.composer.dropToAttach') : t('team.composer.dropHint') }}</span>
          <span v-if="draggingLabel" class="max-w-[200px] truncate font-mono font-semibold text-ink-pen">
            {{ draggingLabel }}
          </span>
        </div>
        <UiButton
          variant="quiet"
          size="sm"
          :class="ATTACH_CLASSES"
          :aria-label="t('team.composer.attachLabel')"
          :title="t('team.composer.attachLabel')"
          :disabled="attachments.saving.value || isThreadDone"
          data-testid="conversation-composer-attach"
          @press="attachments.pickFiles()"
        >
          <svg viewBox="0 0 24 24" :class="ICON_SIZE_CLASSES" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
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
          test-id="conversation-agent-picker"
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
        <div :class="expanded ? FIELD_WRAP_EXPANDED_CLASSES : FIELD_WRAP_CLASSES">
          <div
            ref="mirror"
            aria-hidden="true"
            :class="`pointer-events-none absolute inset-0 z-10 overflow-hidden whitespace-pre-wrap ${FIELD_TEXT_CLASSES}`"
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
          </div>
          <textarea
            ref="field"
            v-model="draft"
            rows="1"
            role="combobox"
            aria-autocomplete="list"
            :aria-expanded="menuOpen"
            :aria-controls="menuOpen && menuCount > 0 ? listboxId : undefined"
            :aria-activedescendant="activeOptionId"
            :aria-label="t('team.composer.fieldLabel')"
            :placeholder="voice.liveWords.value.length > 0 ? '' : placeholder"
            :disabled="isThreadDone"
            :class="[expanded ? FIELD_EXPANDED_CLASSES : FIELD_CLASSES, 'disabled:cursor-not-allowed disabled:opacity-60']"
            data-testid="conversation-composer-field"
            @keydown="onFieldKeydown"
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
          :disabled="isThreadDone"
          test-id="conversation-composer-mic"
          @toggle="void toggleMicrophone()"
          @setup-complete="void toggleMicrophone()"
          @dismiss-setup="voice.needsSetup.value = false"
        />
        <ExpandEditorButton v-if="expanded" data-testid="conversation-composer-expand" @press="promptModalOpen = true" />
      </div>
      <UiButton variant="primary" size="lg" :class="SEND_CLASSES" :aria-label="t('team.composer.sendLabel')" :title="t('team.composer.sendLabel')" :disabled="!canSend" @press="submit">
        <svg viewBox="0 0 20 20" class="size-3.5 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3.5 10.2c4.2-.2 8.4-.1 12.6-.2" />
          <path d="M11.8 5.2c1.6 1.7 3.1 3.3 4.7 4.8-1.6 1.6-3.2 3.2-4.8 4.8" />
        </svg>
      </UiButton>
    </div>
    <PromptEditorModal
      v-model:draft="draft"
      :open="promptModalOpen"
      @close="closePromptModal"
      @submit="submitFromModal"
    />
    <UiImageViewer
      :src="expandedAttachment ? (attachmentPreviews[expandedAttachment.path] ?? null) : null"
      :alt="expandedAttachment?.name ?? ''"
      @close="expandedAttachment = null"
    />
  </div>
</template>
