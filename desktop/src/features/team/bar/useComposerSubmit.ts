import { computed, ref } from 'vue'
import { t } from '../../../i18n'
import { DEFAULT_RECIPIENT } from '../agents'
import { mentionSpans } from '../composerMentions'
import { rebuildQueueText } from '../queueItemText'
import { expandCommand, parseBtwTarget, parseLocalCommand } from '../slashCommands'
import {
  composerDraftKey,
  useConversationDrafts,
  type ComposerScope,
} from '../useConversationDrafts'
import { useBtw } from './useBtw'
import { agentName } from '../agents'
import { useProjects } from '../../projects/useProjects'
import { useTriage } from '../../backlog/useTriage'
import { recordRoutingDecision, routeMessageDecision, type RoutingCandidate } from '../decisionApi'
import { useRunItem } from '../../backlog/useRunItem'
import { isUnassigned } from '../../backlog/backlogTypes'
import { useAgentControl } from '../../panel/useAgentControl'
import { saveProjectMemory } from '../../memory/learningApi'
import type { Agent } from '../events'
import { useConnection } from '../useConnection'
import { useRequests } from '../useRequests'
import { useRequestNotices } from '../../balloon/useRequestNotices'
import { useNavigation } from '../../../shell/useNavigation'
import { useBacklog } from '../../backlog/useBacklog'
import { useThreads } from '../useThreads'
import { isScreenThreadDone } from '../threadStatus'
import { screenDestination } from '../screenRecipient'
import { useFeed } from '../useFeed'
import { useRoster } from '../useRoster'
import { useChannels } from '../../channels/useChannels'
import { useProviders } from '../../providers/useProviders'
import type { DeliveryMode } from './deliveryMode'
import { useArtifacts } from '../../artifacts/useArtifacts'
import { expandDraftTokens } from '../draftTokens'
import { GENERAL_CHANNEL_ID } from '../../channels/channelRouting'
import { prototypeBarRoute } from '../../prototype/prototypeAgentRequest'
import { resolvePrototypeRouteTarget } from '../../prototype/prototypeThread'
import { usePrototypeEditor } from '../../prototype/usePrototypeEditor'
import { useEphemeral } from '../../workHub/ephemeral/useEphemeral'
import { quoteBlock } from '../quote'
import { useQueueEditDraft } from '../useQueueEditDraft'
import { requestMatchesScreen } from '../useQueueItems'

const QUOTE_MAX_LINES = 12

// Rascunho é persistido automaticamente por contexto (conversa/barra), sobrevivendo à troca de página sem modal.

export function useComposerSubmit(scope: ComposerScope = 'bar', worktreePath?: () => string) {
  const connection = useConnection()
  const requests = useRequests()
  const requestNotices = useRequestNotices()
  const feed = useFeed()
  const navigation = useNavigation()
  const channels = useChannels()
  const roster = useRoster()
  const providers = useProviders()
  const draftsStore = useConversationDrafts()
  const deliveryMode = ref<DeliveryMode>('auto')
  const projects = useProjects()
  const artifacts = useArtifacts()

  const baseDraftKey = computed(() =>
    composerDraftKey(scope, projects.selected?.id, feed.screen),
  )
  const editingRequest = computed(() => {
    if (scope !== 'conversation') return null
    const active = requests.editingRequest
    if (!active || !requestMatchesScreen(active, feed.screen, projects.selected?.id)) return null
    return active
  })
  const editTarget = computed(() => {
    const active = editingRequest.value
    if (!active) return null
    return {
      id: active.id,
      text: active.text,
      projectId: active.projectId,
      attachments: active.attachmentItems ?? [],
    }
  })
  const queueEdit = useQueueEditDraft({
    baseDraftKey,
    editingItem: editTarget,
    isStillEditing: (id) => requests.queue.some((request) => request.id === id && request.editing),
    onCancel: (id) => requests.cancelEdit(id),
  })
  const { draftKey, attachments: composerAttachments, cancelEdit: cancelQueueEdit } = queueEdit
  const draft = computed({
    get: () => draftsStore.getText(draftKey.value),
    set: (value: string) => draftsStore.setText(draftKey.value, value),
  })
  const confirmed = computed({
    get: () => draftsStore.getConfirmed(draftKey.value),
    set: (value: Set<Agent>) => draftsStore.setConfirmed(draftKey.value, value),
  })

  const isThreadDone = computed(() =>
    isScreenThreadDone(
      feed.screen,
      (id) => useThreads().find(id),
      (id) => useBacklog().items.find((item) => item.id === id)?.column,
    ),
  )

  async function submit(): Promise<void> {
    if (isThreadDone.value) return
    const text = expandDraftTokens(draft.value.trim(), {
      artifact: (id) => artifacts.documents.find((document) => document.id === id)?.title ?? null,
      group: (id) => artifacts.groups.find((group) => group.id === id)?.name ?? null,
    })
    if (editingRequest.value) {
      if (connection.checking || composerAttachments.saving.value) return
      const active = editingRequest.value
      const parsed = queueEdit.parsedFor(active.id)
      const editKey = draftKey.value
      const batch = composerAttachments.take(editKey)
      const rebuilt = parsed ? rebuildQueueText(parsed, text) : text
      if (rebuilt.trim() === '' && batch.ids.length === 0) {
        composerAttachments.replace(batch.attachments, batch.projectId, editKey)
        return
      }
      if (requests.saveEdit(active.id, rebuilt, batch.ids, batch.attachments)) {
        queueEdit.clearEditDraft(active.id)
      }
      return
    }
    if ((text === '' && composerAttachments.attachments.value.length === 0) || connection.checking || composerAttachments.saving.value) {
      return
    }
    const localCommand = parseLocalCommand(text)
    if (localCommand?.action === 'btw') {
      const parsedBtw = parseBtwTarget(localCommand.arg, roster.agents)
      if (!parsedBtw.question) {
        feed.notify(t('team.commands.btwMissingArg'))
        return
      }
      const mention = parsedBtw.agentId ?? mentionSpans(draft.value, confirmed.value)[0]?.agent ?? null
      const threadAssignee = useThreads().screenAssignee
      const dest = screenDestination(
        navigation.conversationOpen,
        feed.screen,
        channels.channels,
        roster.agents.map((profile) => profile.id),
        mention,
        threadAssignee,
      )
      draft.value = ''
      confirmed.value = new Set()
      void useBtw().ask({
        projectId: projects.selected?.id ?? null,
        agent: dest.to,
        question: parsedBtw.question,
      })
      return
    }
    if (localCommand?.action === 'setup') {
      draft.value = ''
      confirmed.value = new Set()
      providers.openSetup(localCommand.arg)
      return
    }
    if (localCommand?.action === 'triar' || localCommand?.action === 'iniciar') {
      const projectId = projects.selected?.id
      if (projectId === undefined) {
        feed.notify(t('team.commands.selectProjectFirst'))
        return
      }
      const backlog = useBacklog()
      if (backlog.loadedProjectId !== projectId) {
        await backlog.load(projectId)
      }
      const targetColumn = localCommand.action === 'triar' ? 'Backlog' : 'Ready'
      const normalizedArg = localCommand.arg.replace(/^#/, '').trim().toLowerCase()
      const candidates = backlog.items.filter((i) => i.column === targetColumn)
      const item = normalizedArg
        ? candidates.find(
            (i) => i.id.toLowerCase() === normalizedArg || i.title.toLowerCase().includes(normalizedArg),
          )
        : candidates[0]
      draft.value = ''
      confirmed.value = new Set()
      if (!item) {
        feed.notify(
          localCommand.arg
            ? t('team.commands.noItemFoundFor', { column: targetColumn, query: localCommand.arg })
            : t('team.commands.noItemFound', { column: targetColumn }),
        )
        return
      }
      if (localCommand.action === 'triar') {
        if (!isUnassigned(item)) {
          backlog.open(item.id)
          feed.notify(t('team.commands.alreadyAssigned', { id: item.id }))
          return
        }
        await useTriage().requestTriage(item)
        feed.notify(t('team.composer.triageStarted', { id: item.id, title: item.title }))
        navigation.openTriage(item.id)
      } else {
        const runItem = useRunItem()
        if (!runItem.canRun(item.id)) {
          backlog.open(item.id)
          feed.notify(t('team.commands.cannotStartNow', { id: item.id }))
          return
        }
        await runItem.run(item.id)
        feed.notify(t('team.composer.runStarted', { id: item.id, title: item.title }))
      }
      return
    }
    if (localCommand?.action === 'pausar') {
      const projectId = projects.selected?.id
      if (projectId === undefined) {
        feed.notify(t('team.commands.selectProjectPause'))
        return
      }
      const control = useAgentControl()
      const mention = mentionSpans(draft.value, confirmed.value)[0]?.agent ?? null
      const arg = localCommand.arg.replace(/^@/, '').trim().toLowerCase()
      draft.value = ''
      confirmed.value = new Set()
      if (mention || arg) {
        const target =
          mention ??
          roster.agents.find((a) => a.id.toLowerCase() === arg || a.name.toLowerCase() === arg)?.id
        if (!target) {
          feed.notify(t('team.commands.agentNotFound', { name: localCommand.arg }))
          return
        }
        const pausing = !control.isPaused(target, projectId)
        await (pausing ? control.pause(target) : control.resume(target))
        feed.notify(t(pausing ? 'team.commands.agentPaused' : 'team.commands.agentResumed', { name: agentName(target) }))
      } else {
        const anyActive = roster.agents.some((a) => !control.isPaused(a.id, projectId))
        for (const a of roster.agents) {
          if (anyActive && !control.isPaused(a.id, projectId)) {
            await control.pause(a.id)
          } else if (!anyActive && control.isPaused(a.id, projectId)) {
            await control.resume(a.id)
          }
        }
        feed.notify(t(anyActive ? 'team.commands.teamPaused' : 'team.commands.teamResumed'))
      }
      return
    }
    if (localCommand?.action === 'lembrar') {
      const projectId = projects.selected?.id
      if (projectId === undefined) {
        feed.notify(t('team.commands.selectProjectMemory'))
        return
      }
      if (!localCommand.arg) {
        feed.notify(t('team.commands.rememberMissingArg'))
        return
      }
      draft.value = ''
      confirmed.value = new Set()
      try {
        const saved = await saveProjectMemory(projectId, localCommand.arg)
        feed.notify(t('team.commands.memorySaved', { fact: saved.fact }))
      } catch (error) {
        feed.feed.push({ type: 'error', message: String(error) })
      }
      return
    }
    const mention = mentionSpans(draft.value, confirmed.value)[0]?.agent ?? null
    const backlog = useBacklog()
    const triage = useTriage()
    const threadAssignee = useThreads().screenAssignee
    const triageItem =
      feed.screen.kind === 'triage'
        ? (backlog.items.find((item) => item.id === triage.selectedTriageId && backlog.triagingIds.has(item.id)) ??
          backlog.items.find((item) => backlog.triagingIds.has(item.id)) ??
          null)
        : null
    const triageTarget = triageItem
      ? {
          itemId: triageItem.id,
          agent: isUnassigned(triageItem) ? null : triageItem.who,
          label: triageItem.publicId ?? triageItem.id,
        }
      : null
    const destination = screenDestination(
      navigation.conversationOpen,
      feed.screen,
      channels.channels,
      roster.agents.map((profile) => profile.id),
      mention,
      threadAssignee,
      triageTarget,
    )
    const expandedCommand = expandCommand(text)
    const prototypeEditor = usePrototypeEditor()
    const prototypeTarget = scope === 'bar' && !expandedCommand ? prototypeEditor.barTarget : null
    const prototypeRoute = prototypeTarget
      ? prototypeBarRoute(prototypeTarget, mention, text, prototypeEditor.selectedElements, prototypeEditor.selectedArea)
      : null
    let resolvedChannelId: number | null | undefined = destination.channelId
    let resolvedItemId: string | null | undefined = destination.itemId
    let resolvedRoomId: string | null = null
    let to = destination.to
    if (prototypeRoute && prototypeTarget) {
      to = prototypeRoute.to
      const projectId = projects.selected?.id
      const routeDestination =
        projectId !== undefined
          ? await resolvePrototypeRouteTarget({
              projectId,
              documentId: prototypeTarget.documentId,
              title: prototypeTarget.title,
              agent: prototypeRoute.to,
              itemId: prototypeTarget.itemId,
              originRoomId: prototypeTarget.originRoomId,
            })
          : { kind: 'none' as const }
      if (routeDestination.kind === 'room') {
        resolvedRoomId = routeDestination.roomId
      } else if (routeDestination.kind === 'card') {
        resolvedItemId = routeDestination.itemId
        resolvedChannelId = undefined
      } else {
        resolvedItemId = undefined
        resolvedChannelId = destination.channelId ?? GENERAL_CHANNEL_ID
      }
    }
    const channelId = resolvedChannelId
    const itemId = resolvedItemId
    const originDraftKey = draftKey.value
    const pending = draftsStore.getText(originDraftKey)
    const pendingQuote = requests.pendingQuote
    // O watch do rascunho esvazia as menções confirmadas; guardá-las antes permite restaurá-las na falha.
    const pendingConfirmed = draftsStore.getConfirmed(originDraftKey)
    const batch = composerAttachments.take(originDraftKey)
    const rawBody = prototypeRoute?.body ?? expandedCommand?.text ?? text
    const finalBody = pendingQuote ? `${quoteBlock(pendingQuote, QUOTE_MAX_LINES)}\n\n${rawBody}` : rawBody
    draftsStore.setText(originDraftKey, '')
    requests.clearPendingQuote()
    // A rejeição do comando chega depois do envio: o usuário pode já ter digitado de novo, e isso não se sobrescreve.
    const restore = (): void => {
      if (draftsStore.getText(originDraftKey) === '') {
        draftsStore.setText(originDraftKey, pending)
        draftsStore.setConfirmed(originDraftKey, pendingConfirmed)
      }
      if (pendingQuote && requests.pendingQuote === null) {
        requests.requestQuote(pendingQuote)
      }
      composerAttachments.restore(batch, originDraftKey)
    }
    const forceMode = deliveryMode.value === 'auto' ? undefined : deliveryMode.value
    deliveryMode.value = 'auto'
    let resolvedTo = expandedCommand ? (to ?? DEFAULT_RECIPIENT) : to
    // Complemento de auto-roteamento via Vokia Decision quando não há @menção explícita em canais (fora do protótipo).
    const currentScreen = feed.screen
    if (!prototypeRoute && mention === null && currentScreen.kind === 'channel' && rawBody.trim().length >= 4) {
      const activeChannel =
        currentScreen.channel !== 'geral'
          ? channels.channels.find((c) => c.id === currentScreen.channel) ?? null
          : null
      const pool = activeChannel
        ? roster.agents.filter((a) => activeChannel.members.includes(a.id))
        : roster.agents
      if (pool.length > 0) {
        const candidates: RoutingCandidate[] = pool.map((a) => ({
          id: a.id,
          name: a.name,
          role: a.role,
          instructions: a.extraInstructions ?? '',
        }))
        const decision = await routeMessageDecision(rawBody, candidates).catch(() => null)
        if (decision?.agentId && decision.confidence >= 0.58) {
          resolvedTo = decision.agentId
        }
      }
    }
    if (resolvedTo) {
      void recordRoutingDecision(rawBody, resolvedTo, true).catch(() => {})
    }
    if (resolvedRoomId !== null) {
      const sent = await useEphemeral().sendDirectNow(resolvedRoomId, finalBody)
      if (!sent) restore()
      return
    }
    if (
      !(await requests.send(finalBody, resolvedTo, {
        channelId: channelId ?? undefined,
        itemId: itemId ?? undefined,
        attachments: batch.ids,
        attachmentItems: batch.attachments,
        attachmentsProjectId: batch.projectId,
        userAuthored: true,
        worktreePath: worktreePath?.(),
        force: forceMode,
        onEnqueued: requestNotices.announceSent,
        onQueued: requestNotices.markBackendQueued,
        onRejected: restore,
      }))
    ) {
      restore()
    }
  }

  return { draft, confirmed, deliveryMode, attachments: composerAttachments, isThreadDone, editingRequest, cancelQueueEdit, submit }
}
