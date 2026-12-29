import { computed, onScopeDispose, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import { useNavigation } from '../../shell/useNavigation'
import { useBacklog } from '../backlog/useBacklog'
import { GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import { listRecentChannels, type RecentChannel } from '../channels/channelsApi'
import { useChannels } from '../channels/useChannels'
import { useProjects } from '../projects/useProjects'
import { useActiveLlm } from '../providers/useActiveLlm'
import { DEFAULT_RECIPIENT } from '../team/agents'
import { onEvent } from '../team/eventRegistry'
import { useFeed } from '../team/useFeed'
import { useRoster } from '../team/useRoster'
import {
  listGlobalActiveThreads,
  listPinnedThreads,
  setThreadPinned as invokeSetThreadPinned,
  type EphemeralRoom,
  type GlobalActiveThread,
  type PromoteEphemeralResult,
} from './ephemeral/ephemeralApi'
import { useExecutionMode } from '../permissions/useExecutionMode'
import { DRAFT_ROOM_ID, useEphemeral } from './ephemeral/useEphemeral'
import { useSidebarScope } from './sidebar/useSidebarScope'

// Um turno emite vários eventos seguidos: a lista recarrega uma vez, depois do último.
const RELOAD_DELAY_MS = 400

type ThreadRef = Pick<GlobalActiveThread, 'projectId' | 'itemId'>
type NewThread = Omit<EphemeralRoom, 'id' | 'createdAt' | 'lastActivityAt'>

export const useWorkHub = defineStore('workHub', () => {
  const projects = useProjects()
  const backlog = useBacklog()
  const navigation = useNavigation()
  const feed = useFeed()
  const roster = useRoster()
  const ephemeral = useEphemeral()
  const scope = useSidebarScope()
  const channels = useChannels()
  const activeLlm = useActiveLlm()

  const threads = ref<GlobalActiveThread[]>([])
  const pinnedKeys = ref<string[]>([])
  const recentChannels = ref<RecentChannel[]>([])
  const pinnedSet = computed(() => new Set(pinnedKeys.value))
  const conversion = ref<{ room: EphemeralRoom; mode: 'task' | 'channel' } | null>(null)
  const settingsRoomId = ref<string | null>(null)
  const switchingProject = ref(false)
  let reloadTimer: ReturnType<typeof setTimeout> | undefined

  const selectedRoom = computed(() => {
    const view = navigation.workView
    return view.kind === 'room' ? (ephemeral.rooms.find((room) => room.id === view.roomId) ?? null) : null
  })

  function isThreadOpen(thread: ThreadRef): boolean {
    const screen = feed.screen
    return navigation.conversationOpen && projects.selected?.id === thread.projectId && screen.kind === 'thread' && screen.itemId === thread.itemId
  }

  function isChannelOpen(target: number | typeof GENERAL_CHANNEL_NAME, projectId: number): boolean {
    const screen = feed.screen
    return navigation.conversationOpen && projects.selected?.id === projectId && screen.kind === 'channel' && screen.channel === target
  }

  async function reloadThreads(): Promise<void> {
    threads.value = await listGlobalActiveThreads()
  }

  async function reloadPinnedThreads(): Promise<void> {
    pinnedKeys.value = await listPinnedThreads()
  }

  function isPinned(key: string): boolean {
    return pinnedSet.value.has(key)
  }

  async function setThreadPinned(key: string, pinned: boolean): Promise<void> {
    pinnedKeys.value = await invokeSetThreadPinned(key, pinned)
  }

  async function reloadRecentChannels(): Promise<void> {
    recentChannels.value = await listRecentChannels()
  }

  async function load(): Promise<void> {
    if (!activeLlm.loaded) void activeLlm.load()
    try {
      await Promise.all([reloadThreads(), reloadPinnedThreads(), reloadRecentChannels(), ephemeral.loadRooms()])
    } catch (error) {
      console.warn('[work-hub] falha ao carregar as conversas:', error)
    }
  }

  function scheduleReload(): void {
    clearTimeout(reloadTimer)
    reloadTimer = setTimeout(() => {
      reloadThreads().catch((error) => console.warn('[work-hub] falha ao atualizar as threads:', error))
      reloadRecentChannels().catch((error) => console.warn('[work-hub] falha ao atualizar os canais recentes:', error))
    }, RELOAD_DELAY_MS)
  }

  async function ensureProject(projectId: number): Promise<void> {
    if (projects.selected?.id === projectId) return
    switchingProject.value = true
    try {
      await projects.select(projectId)
    } finally {
      switchingProject.value = false
    }
  }

  async function openThread(thread: ThreadRef): Promise<void> {
    await ensureProject(thread.projectId)
    feed.showScreen({ kind: 'thread', itemId: thread.itemId })
    navigation.openConversation()
  }

  async function openChannel(target: number | typeof GENERAL_CHANNEL_NAME, projectId?: number): Promise<void> {
    if (projectId !== undefined) await ensureProject(projectId)
    feed.showScreen({ kind: 'channel', channel: target })
    navigation.openConversation()
  }

  async function openRoom(roomId: string, projectId?: number | null): Promise<void> {
    const targetProjectId = projectId ?? ephemeral.rooms.find((room) => room.id === roomId)?.projectId ?? null
    if (targetProjectId !== null) await ensureProject(targetProjectId)
    navigation.openRoom(roomId)
  }

  function newThread(projectId: number | null): NewThread {
    return {
      kind: 'chat',
      title: t('workHub.newThread'),
      projectId,
      members: [
        { projectId: null, agentId: DEFAULT_RECIPIENT, agentName: roster.nameOf(DEFAULT_RECIPIENT), avatar: roster.avatarOf(DEFAULT_RECIPIENT) },
      ],
      instructions: '',
      autoCleanupHours: null,
      isTemporary: false,
      providerId: activeLlm.active.cli || null,
      model: null,
      reasoningEffort: null,
    }
  }

  const draftRoom = computed<EphemeralRoom>(() => ({
    ...newThread(scope.project?.id ?? null),
    ...ephemeral.draftChanges,
    id: DRAFT_ROOM_ID,
    createdAt: 0,
    lastActivityAt: 0,
  }))

  async function openNewRoom(thread: NewThread): Promise<string> {
    if (thread.projectId !== null) await ensureProject(thread.projectId)
    const room = await ephemeral.create(thread)
    navigation.openRoom(room.id)
    return room.id
  }

  // Só o rascunho: a thread passa a existir no primeiro envio (persistRoom).
  async function startThread(projectId: number | null): Promise<void> {
    if (projectId !== null) await ensureProject(projectId)
    ephemeral.resetDraft()
    await ephemeral.setProject(DRAFT_ROOM_ID, projectId)
    navigation.openHome()
  }

  async function persistRoom(room: EphemeralRoom): Promise<string> {
    if (room.id !== DRAFT_ROOM_ID) return room.id
    const { id: _draftId, createdAt: _createdAt, lastActivityAt: _lastActivityAt, ...thread } = room
    const roomId = await openNewRoom(thread)
    useExecutionMode().transferRoomMode(DRAFT_ROOM_ID, roomId)
    ephemeral.transferGitRef(DRAFT_ROOM_ID, roomId)
    ephemeral.resetDraft()
    return roomId
  }

  async function discardRoom(room: EphemeralRoom): Promise<void> {
    const wasOpen = selectedRoom.value?.id === room.id
    await ephemeral.discard(room.id)
    if (wasOpen) navigation.openHome()
  }

  async function viewThreadCard(thread: ThreadRef): Promise<void> {
    await ensureProject(thread.projectId)
    backlog.open(thread.itemId)
  }

  function onThreadRenamed(thread: ThreadRef, title: string): void {
    const target = threads.value.find((item) => item.projectId === thread.projectId && item.itemId === thread.itemId)
    if (target) target.title = title
  }

  async function onThreadDeleted(thread: ThreadRef): Promise<void> {
    if (isThreadOpen(thread)) feed.showScreen({ kind: 'channel', channel: GENERAL_CHANNEL_NAME })
    await reloadThreads()
  }

  async function onPromoted(result: PromoteEphemeralResult): Promise<void> {
    await reloadThreads()
    if (result.channelId) await openChannel(result.channelId, result.projectId)
    else if (result.itemId) await openThread({ projectId: result.projectId, itemId: result.itemId })
  }

  // Excluir ou renomear um projeto não emite evento de backlog, e as listas guardam o nome e as conversas dele.
  watch(
    () => JSON.stringify(projects.projects.map(({ id, name }) => [id, name])),
    () => void load(),
  )

  // Renomear, arquivar ou excluir um canal muda os recentes sem chegar mensagem nova.
  watch(() => JSON.stringify(channels.allChannels.map(({ id, name, archivedAt }) => [id, name, archivedAt])), scheduleReload)

  const unregister = [onEvent('backlog-changed', scheduleReload), onEvent('message', scheduleReload)]
  onScopeDispose(() => {
    clearTimeout(reloadTimer)
    unregister.forEach((off) => off())
  })
  void load()

  return {
    threads,
    pinnedKeys,
    recentChannels,
    selectedRoom,
    draftRoom,
    conversion,
    settingsRoomId,
    switchingProject,
    isThreadOpen,
    isChannelOpen,
    isPinned,
    setThreadPinned,
    reloadThreads,
    openThread,
    openChannel,
    openRoom,
    startThread,
    persistRoom,
    discardRoom,
    viewThreadCard,
    onThreadRenamed,
    onThreadDeleted,
    onPromoted,
  }
})
