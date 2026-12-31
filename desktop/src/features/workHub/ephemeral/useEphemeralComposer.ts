import { computed, nextTick, ref, watch, type ComputedRef, type Ref } from 'vue'
import { useArtifacts } from '../../artifacts/useArtifacts'
import { extractAttachments, formatAttachmentsBlock, isImageAttachmentPath } from '../../attachments/attachmentBlock'
import type { Attachment } from '../../attachments/attachmentsApi'
import type { ExecutionMode } from '../../permissions/executionModes'
import { useProviderCommands } from '../../providers/useProviderCommands'
import { findAgentMentions } from '../../team/agentMentions'
import { useComposerMenus } from '../../team/bar/useComposerMenus'
import { rebuildQueueTextWithoutAttachments } from '../../team/queueItemText'
import { useQueueEditDraft } from '../../team/useQueueEditDraft'
import { quoteBlock } from '../../team/quote'
import type { QuotedMessage } from '../../team/useRequests'
import { draftInserter } from '../../team/composer/draftInsertion'
import { useComposerVoice } from '../../team/composer/useComposerVoice'
import { useHighlightSegments } from '../../team/composer/useHighlightSegments'
import { useInlineAttachments } from '../../team/composer/useInlineAttachments'
import { useFileTrigger } from '../../team/conversationComposer/useFileTrigger'
import { useWorkspaceFileDrop } from '../../team/conversationComposer/useWorkspaceFileDrop'
import { expandDraftTokens } from '../../team/draftTokens'
import { expandCommand, SLASH_COMMANDS, type MenuCommand } from '../../team/slashCommands'
import { useConversationDrafts } from '../../team/useConversationDrafts'
import { useRoster } from '../../team/useRoster'
import type { EphemeralRoom } from './ephemeralApi'
import type { SelectedGitRef } from './gitRefs'
import { isDirectProviderRoom, roomTurnTarget } from './roomTurnTarget'
import { submitRoomTurn } from './submitRoomTurn'
import { useEphemeral } from './useEphemeral'

const QUOTE_MAX_LINES = 8
const DEFAULT_PROVIDER_ID = 'claude'

export function useEphemeralComposer(params: {
  room: ComputedRef<EphemeralRoom>
  hasMessages: ComputedRef<boolean>
  selectedRef: Ref<SelectedGitRef | null>
  executionMode: Ref<ExecutionMode>
  emptyInput: Ref<HTMLTextAreaElement | undefined>
  activeInput: Ref<HTMLTextAreaElement | null>
  emptyMirror: Ref<HTMLElement | undefined>
  activeMirror: Ref<HTMLElement | undefined>
  onAfterSend: () => void
}) {
  const { room, hasMessages, selectedRef, executionMode } = params
  const drafts = useConversationDrafts()
  const artifacts = useArtifacts()
  const roster = useRoster()
  const ephemeral = useEphemeral()

  const baseDraftKey = computed(() => `ephemeral:${room.value.id}`)
  const editingQueued = computed(() => ephemeral.queuedOf(room.value.id).find((item) => item.editing) ?? null)

  function attachmentsFromQueued(item: NonNullable<typeof editingQueued.value>): Attachment[] {
    if (item.attachments?.length) return [...item.attachments]
    return extractAttachments(item.text).attachments.map((att) => ({
      id: att.path,
      name: att.name,
      kind: isImageAttachmentPath(att.name) ? 'image' : att.label.toLowerCase() === 'pdf' ? 'pdf' : 'file',
      size: 0,
      path: att.path,
    }))
  }

  const editTarget = computed(() => {
    const active = editingQueued.value
    if (!active) return null
    return {
      id: active.id,
      text: active.text,
      projectId: room.value.projectId,
      attachments: attachmentsFromQueued(active),
    }
  })

  const queueEdit = useQueueEditDraft({
    baseDraftKey,
    editingItem: editTarget,
    keyPrefix: 'ephemeral',
    isStillEditing: (id) =>
      Object.values(ephemeral.queuedByRoom).some((list) => list.some((item) => item.id === id && item.editing)),
    onCancel: (id) => ephemeral.cancelEditQueuedMessage(room.value.id, id),
    onFocus: (caretPos) => void placeCaret(caretPos),
  })
  const { draftKey, attachments, cancelEdit: cancelQueueEdit } = queueEdit
  const draft = computed<string>({
    get: () => drafts.getText(draftKey.value),
    set: (value) => drafts.setText(draftKey.value, value),
  })
  const confirmed = ref<Set<string>>(new Set())
  const caret = ref(0)
  const pendingQuote = ref<QuotedMessage | null>(null)
  watch(
    () => room.value.id,
    () => (pendingQuote.value = null),
  )
  // Campo fica sempre destravado para digitar/enfileirar enquanto o agente responde.
  const locked = computed(() => false)

  const currentField = computed<HTMLTextAreaElement | undefined>(() =>
    (hasMessages.value ? params.activeInput.value : params.emptyInput.value) ?? undefined,
  )
  const currentMirror = computed<HTMLElement | undefined>(() =>
    hasMessages.value ? params.activeMirror.value : params.emptyMirror.value,
  )

  function syncCaret(): void {
    const el = currentField.value
    caret.value = el?.selectionStart ?? draft.value.length
    const mirror = currentMirror.value
    if (mirror && el) {
      mirror.scrollTop = el.scrollTop
      mirror.scrollLeft = el.scrollLeft
    }
  }

  async function placeCaret(position: number): Promise<void> {
    await nextTick()
    const el = currentField.value
    el?.focus()
    el?.setSelectionRange(position, position)
    syncCaret()
  }

  const draftState = { draft, caret, confirmed, placeCaret }
  const voice = useComposerVoice(draftState)
  const providerCommands = useProviderCommands(
    computed(() =>
      isDirectProviderRoom(room.value)
        ? { providerId: room.value.providerId || DEFAULT_PROVIDER_ID, projectId: room.value.projectId }
        : null,
    ),
  )
  const menuCommands = computed<readonly MenuCommand[] | null>(() => {
    if (!isDirectProviderRoom(room.value)) return null
    const native = providerCommands.commands.value.map(({ name, description, argumentHint }) => ({
      id: name,
      description,
      argumentHint,
      enabled: true,
    }))
    const expandable = SLASH_COMMANDS.filter(
      (command) => command.prompt !== undefined && !native.some(({ id }) => id === command.id),
    )
    return [...native, ...expandable]
  })
  const menus = useComposerMenus({ draft, caret, confirmed, locked, placeCaret, providerCommands: menuCommands })
  watch([menus.menuKind, () => room.value.providerId, () => room.value.projectId], ([kind]) => {
    if (kind === 'command') void providerCommands.load()
  })
  const fileTrigger = useFileTrigger({ draft, caret, placeCaret, menuOpen: menus.menuOpen })
  const inline = useInlineAttachments({
    draft,
    placeCaret,
    attachments,
    field: currentField,
    disabled: () => false,
  })
  const highlight = useHighlightSegments(draft, attachments)
  const drop = useWorkspaceFileDrop({
    attachments,
    disabled: () => false,
    insertText: draftInserter(draftState),
  })

  watch(draft, (text) => {
    const present = new Set(findAgentMentions(text, roster.agents).map((m) => m.agent.id))
    const same =
      present.size === confirmed.value.size && [...present].every((id) => confirmed.value.has(id))
    if (!same) confirmed.value = present
  })

  async function send(): Promise<void> {
    const rawTrimmed = draft.value.trim()
    const attachedList = [...attachments.attachments.value]
    if (!rawTrimmed && attachedList.length === 0) return

    if (editingQueued.value) {
      const active = editingQueued.value
      const parsed = queueEdit.parsedFor(active.id)
      const expandedTokens = expandDraftTokens(rawTrimmed, {
        artifact: (id) => artifacts.documents.find((doc) => doc.id === id)?.title ?? null,
        group: (id) => artifacts.groups.find((group) => group.id === id)?.name ?? null,
      })
      const isNative = providerCommands.commands.value.some(({ name }) => expandedTokens.split(/\s/, 1)[0] === `/${name}`)
      const expandedCmd = isNative ? null : expandCommand(expandedTokens)
      const nextText = expandedCmd?.text ?? expandedTokens
      const body = parsed ? rebuildQueueTextWithoutAttachments(parsed, nextText) : nextText
      const attachBlock = formatAttachmentsBlock(attachedList, {
        directProvider: room.value.members.length === 0,
      })
      const finalText = attachBlock ? `${body}${body.trim() ? '\n\n' : ''}${attachBlock}` : body
      if (ephemeral.editQueuedMessage(room.value.id, active.id, finalText, undefined, attachedList)) {
        queueEdit.clearEditDraft(active.id)
      }
      return
    }

    if (rawTrimmed === '/clear' && attachedList.length === 0) {
      drafts.clear(draftKey.value)
      await ephemeral.clearRoom(room.value.id)
      return
    }

    const expandedTokens = expandDraftTokens(rawTrimmed, {
      artifact: (id) => artifacts.documents.find((doc) => doc.id === id)?.title ?? null,
      group: (id) => artifacts.groups.find((group) => group.id === id)?.name ?? null,
    })
    const isNative = providerCommands.commands.value.some(({ name }) => expandedTokens.split(/\s/, 1)[0] === `/${name}`)
    const expandedCmd = isNative ? null : expandCommand(expandedTokens)
    const body = expandedCmd?.text ?? expandedTokens
    const attachBlock = formatAttachmentsBlock(attachedList, {
      directProvider: room.value.members.length === 0,
    })
    const message = attachBlock ? `${body}${body ? '\n\n' : ''}${attachBlock}` : body
    const text = pendingQuote.value ? `${quoteBlock(pendingQuote.value, QUOTE_MAX_LINES)}\n\n${message}` : message

    const initialRoomId = room.value.id
    const target = roomTurnTarget(text, room.value, roster)
    const options = {
      cwdOverride: selectedRef.value?.path ?? null,
      executionMode: executionMode.value,
    }

    const originDraftKey = draftKey.value
    drafts.clear(originDraftKey)
    attachments.take(originDraftKey)
    pendingQuote.value = null

    // Se já houver um turno em andamento nesta thread, enfileira para rodar logo em seguida.
    if (ephemeral.isSending(initialRoomId)) {
      ephemeral.enqueueMessage(initialRoomId, text, target, options, attachedList)
      params.onAfterSend()
      return
    }

    const turn = submitRoomTurn({ room: room.value, text, target, options })
    params.onAfterSend()
    await turn
  }

  function onKeydown(event: KeyboardEvent): void {
    if (menus.menuOpen.value) {
      menus.onKeydown(event)
      if (event.defaultPrevented) return
    }
    if (event.key === 'Escape' && editingQueued.value) {
      event.preventDefault()
      cancelQueueEdit()
      return
    }
    if (event.key === 'Enter' && !event.isComposing && !event.shiftKey) {
      event.preventDefault()
      void send()
    }
  }

  return {
    draft,
    pendingQuote,
    attachments,
    editingQueued,
    cancelQueueEdit,
    voice,
    menus,
    providerCommands,
    fileTrigger,
    inline,
    highlight,
    drop,
    syncCaret,
    placeCaret,
    send,
    onKeydown,
  }
}
