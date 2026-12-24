import { computed, nextTick, ref, watch, type ComputedRef, type Ref } from 'vue'
import { useArtifacts } from '../../artifacts/useArtifacts'
import {
  ATTACHMENTS_FOOTER,
  ATTACHMENTS_HEADER,
  formatSize,
} from '../../attachments/attachmentBlock'
import type { Attachment as SavedAttachment } from '../../attachments/attachmentsApi'
import { useComposerAttachments } from '../../attachments/useComposerAttachments'
import type { ExecutionMode } from '../../permissions/executionModes'
import { findAgentMentions } from '../../team/agentMentions'
import { useComposerMenus } from '../../team/bar/useComposerMenus'
import { quoteBlock } from '../../team/quote'
import type { QuotedMessage } from '../../team/useRequests'
import { draftInserter } from '../../team/composer/draftInsertion'
import { useComposerVoice } from '../../team/composer/useComposerVoice'
import { useHighlightSegments } from '../../team/composer/useHighlightSegments'
import { useInlineAttachments } from '../../team/composer/useInlineAttachments'
import { useFileTrigger } from '../../team/conversationComposer/useFileTrigger'
import { useWorkspaceFileDrop } from '../../team/conversationComposer/useWorkspaceFileDrop'
import { expandDraftTokens } from '../../team/draftTokens'
import { expandCommand, parseLocalCommand } from '../../team/slashCommands'
import { useConversationDrafts } from '../../team/useConversationDrafts'
import { useRoster } from '../../team/useRoster'
import { useWorkHub } from '../useWorkHub'
import type { EphemeralRoom } from './ephemeralApi'
import type { PendingTurnTarget } from './ephemeralTurnState'
import type { SelectedGitRef } from './GitRefPicker.vue'
import { useEphemeral } from './useEphemeral'

const QUOTE_MAX_LINES = 8

function formatAttachmentsBlock(list: readonly SavedAttachment[]): string {
  if (list.length === 0) return ''
  const lines = list.map((a) => {
    const details = [a.kind, formatSize(a.size)].filter(Boolean).join(', ')
    return `- ${a.name} (${details}): ${a.path}`
  })
  return `${ATTACHMENTS_HEADER}\n${lines.join('\n')}\n\n${ATTACHMENTS_FOOTER}`
}

export function useEphemeralComposer(params: {
  room: ComputedRef<EphemeralRoom>
  providerLabel: ComputedRef<string>
  hasMessages: ComputedRef<boolean>
  selectedRef: Ref<SelectedGitRef | null>
  executionMode: Ref<ExecutionMode>
  emptyInput: Ref<HTMLTextAreaElement | undefined>
  activeInput: Ref<HTMLTextAreaElement | null>
  emptyMirror: Ref<HTMLElement | undefined>
  activeMirror: Ref<HTMLElement | undefined>
  onAfterSend: () => void
}) {
  const { room, providerLabel, hasMessages, selectedRef, executionMode } = params
  const drafts = useConversationDrafts()
  const artifacts = useArtifacts()
  const roster = useRoster()
  const ephemeral = useEphemeral()
  const workHub = useWorkHub()
  const attachments = useComposerAttachments()

  const draftKey = computed(() => `ephemeral:${room.value.id}`)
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
  const menus = useComposerMenus({ draft, caret, confirmed, locked, placeCaret })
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

  function resolvePendingTarget(text: string): PendingTurnTarget {
    const mentions = findAgentMentions(text, roster.agents)
    if (mentions.length > 0) {
      const m = mentions[0].agent
      return {
        targetAgentId: m.id,
        targetAgentName: m.name,
        providerId: m.cli || room.value.providerId,
        model: m.model || room.value.model,
      }
    }
    const member =
      room.value.members.find((m) => m.agentId.toLowerCase() === 'ember') ?? room.value.members[0]
    const targetAgentId = member?.agentId || room.value.providerId || 'ember'
    const targetAgentName =
      member?.agentName || roster.nameOf(targetAgentId) || providerLabel.value
    return {
      targetAgentId,
      targetAgentName,
      providerId: room.value.providerId,
      model: room.value.model,
    }
  }

  async function send(): Promise<void> {
    const rawTrimmed = draft.value.trim()
    const attachedList = [...attachments.attachments.value]
    if (!rawTrimmed && attachedList.length === 0) return

    const local = parseLocalCommand(rawTrimmed)
    if (rawTrimmed === '/clear' && attachedList.length === 0) {
      drafts.clear(draftKey.value)
      await ephemeral.clearRoom(room.value.id)
      return
    }
    void local

    const expandedTokens = expandDraftTokens(rawTrimmed, {
      artifact: (id) => artifacts.documents.find((doc) => doc.id === id)?.title ?? null,
      group: (id) => artifacts.groups.find((group) => group.id === id)?.name ?? null,
    })
    const expandedCmd = expandCommand(expandedTokens)
    const body = expandedCmd?.text ?? expandedTokens
    const attachBlock = formatAttachmentsBlock(attachedList)
    const message = attachBlock ? `${body}${body ? '\n\n' : ''}${attachBlock}` : body
    const text = pendingQuote.value ? `${quoteBlock(pendingQuote.value, QUOTE_MAX_LINES)}\n\n${message}` : message

    const initialRoomId = room.value.id
    const target = resolvePendingTarget(text)
    const options = {
      cwdOverride: selectedRef.value?.path ?? null,
      executionMode: executionMode.value,
    }

    drafts.clear(draftKey.value)
    attachments.take()
    pendingQuote.value = null

    // Se já houver um turno em andamento nesta thread, enfileira para rodar logo em seguida.
    if (ephemeral.isSending(initialRoomId)) {
      ephemeral.enqueueMessage(initialRoomId, text, target, options)
      params.onAfterSend()
      return
    }

    ephemeral.startPendingTurn(initialRoomId, text, target)
    params.onAfterSend()
    try {
      const roomId = await workHub.persistRoom(room.value)
      if (roomId !== initialRoomId) {
        ephemeral.transferPendingTurn(initialRoomId, roomId)
      }
      await ephemeral.sendTurn(roomId, text, options, target)
    } catch (e) {
      ephemeral.clearPendingTurn(initialRoomId)
      ephemeral.setError(room.value.id, String(e))
    }
  }

  function onKeydown(event: KeyboardEvent): void {
    if (menus.menuOpen.value) {
      menus.onKeydown(event)
      if (event.defaultPrevented) return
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
    voice,
    menus,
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
