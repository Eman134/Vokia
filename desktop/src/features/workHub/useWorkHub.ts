import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { useNavigation } from '../../shell/useNavigation'
import { useBacklog } from '../backlog/useBacklog'
import { GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import { useProjects } from '../projects/useProjects'
import { useFeed } from '../team/useFeed'
import {
  listGlobalActiveThreads,
  type EphemeralRoom,
  type GlobalActiveThread,
  type PromoteEphemeralResult,
} from './ephemeral/ephemeralApi'
import { useEphemeral } from './ephemeral/useEphemeral'

export interface ChannelCategory {
  id: string
  name: string
  channelIds: number[]
  includeGeneral?: boolean
}

const DEFAULT_CATEGORY_ID = 'default'
const STORAGE_PREFIX = 'vokia.workHub.channelCategories.'

function storageKey(projectId: number): string {
  return `${STORAGE_PREFIX}${projectId}`
}

function loadCategoriesFromStorage(projectId: number | null): ChannelCategory[] {
  if (projectId === null || typeof localStorage === 'undefined') return []
  try {
    const raw = localStorage.getItem(storageKey(projectId))
    if (!raw) return []
    const parsed = JSON.parse(raw)
    if (!Array.isArray(parsed)) return []
    return parsed.filter(
      (c): c is ChannelCategory =>
        c &&
        typeof c.id === 'string' &&
        typeof c.name === 'string' &&
        Array.isArray(c.channelIds),
    )
  } catch {
    return []
  }
}

function saveCategoriesToStorage(projectId: number | null, categories: ChannelCategory[]): void {
  if (projectId === null || typeof localStorage === 'undefined') return
  try {
    localStorage.setItem(storageKey(projectId), JSON.stringify(categories))
  } catch {
    // Ignora falha de quota/storage privado.
  }
}

export const useWorkHub = defineStore('workHub', () => {
  const projects = useProjects()
  const backlog = useBacklog()
  const navigation = useNavigation()
  const feed = useFeed()
  const ephemeral = useEphemeral()

  const threads = ref<GlobalActiveThread[]>([])
  const selectedThread = ref<GlobalActiveThread | null>(null)
  const selectedChannel = ref<number | typeof GENERAL_CHANNEL_NAME | null>(null)
  const selectedEphemeralId = ref<string | null>(null)
  const projectFilterId = ref<number | null>(null)
  const conversion = ref<{ room: EphemeralRoom; mode: 'task' | 'channel' } | null>(null)
  const settingsRoomId = ref<string | null>(null)
  const switchingProject = ref(false)
  const initialized = ref(false)

  // Categorias de canais (estilo Discord) por projeto.
  const categoriesByProject = ref<Record<number, ChannelCategory[]>>({})
  const defaultCategoryNames = ref<Record<number, string>>({})

  function ensureProjectCategories(projectId: number): ChannelCategory[] {
    if (!(projectId in categoriesByProject.value)) {
      categoriesByProject.value[projectId] = loadCategoriesFromStorage(projectId)
    }
    return categoriesByProject.value[projectId]
  }

  function getDefaultCategoryName(projectId: number | null, fallback: string): string {
    if (projectId === null) return fallback
    if (projectId in defaultCategoryNames.value) return defaultCategoryNames.value[projectId]
    try {
      const saved = localStorage.getItem(`${STORAGE_PREFIX}defaultName.${projectId}`)
      if (saved && saved.trim()) {
        defaultCategoryNames.value[projectId] = saved.trim()
        return saved.trim()
      }
    } catch {
      // Ignora erro de storage.
    }
    return fallback
  }

  function setDefaultCategoryName(projectId: number | null, name: string): void {
    const clean = name.trim()
    if (projectId === null || !clean) return
    defaultCategoryNames.value = { ...defaultCategoryNames.value, [projectId]: clean }
    try {
      localStorage.setItem(`${STORAGE_PREFIX}defaultName.${projectId}`, clean)
    } catch {
      // Ignora erro de storage.
    }
  }

  function categoriesFor(projectId: number | null): ChannelCategory[] {
    if (projectId === null) return []
    return ensureProjectCategories(projectId)
  }

  function createCategory(projectId: number | null, name: string): ChannelCategory | null {
    const clean = name.trim()
    if (projectId === null || !clean) return null
    const current = [...ensureProjectCategories(projectId)]
    const created: ChannelCategory = {
      id: `cat-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      name: clean,
      channelIds: [],
    }
    current.push(created)
    categoriesByProject.value = { ...categoriesByProject.value, [projectId]: current }
    saveCategoriesToStorage(projectId, current)
    return created
  }

  function renameCategory(projectId: number | null, categoryId: string, name: string): void {
    const clean = name.trim()
    if (projectId === null || !clean) return
    if (categoryId === DEFAULT_CATEGORY_ID) {
      setDefaultCategoryName(projectId, clean)
      return
    }
    const updated = ensureProjectCategories(projectId).map((cat) =>
      cat.id === categoryId ? { ...cat, name: clean } : cat,
    )
    categoriesByProject.value = { ...categoriesByProject.value, [projectId]: updated }
    saveCategoriesToStorage(projectId, updated)
  }

  function deleteCategory(projectId: number | null, categoryId: string): void {
    if (projectId === null || categoryId === DEFAULT_CATEGORY_ID) return
    const updated = ensureProjectCategories(projectId).filter((cat) => cat.id !== categoryId)
    categoriesByProject.value = { ...categoriesByProject.value, [projectId]: updated }
    saveCategoriesToStorage(projectId, updated)
  }

  function moveChannelToCategory(
    projectId: number | null,
    channelId: number,
    targetCategoryId: string,
  ): void {
    if (projectId === null) return
    const updated = ensureProjectCategories(projectId).map((cat) => {
      const without = cat.channelIds.filter((id) => id !== channelId)
      if (cat.id === targetCategoryId) {
        return { ...cat, channelIds: [...without, channelId] }
      }
      return { ...cat, channelIds: without }
    })
    categoriesByProject.value = { ...categoriesByProject.value, [projectId]: updated }
    saveCategoriesToStorage(projectId, updated)
  }

  const selectedThreadKey = computed(() =>
    selectedThread.value ? `${selectedThread.value.projectId}:${selectedThread.value.itemId}` : null,
  )
  const selectedEphemeralRoom = computed(
    () => ephemeral.rooms.find((r) => r.id === selectedEphemeralId.value) ?? null,
  )

  async function ensureWorkPage(): Promise<void> {
    if (navigation.page !== 'work-hub') {
      navigation.goTo('work-hub')
    }
  }

  async function showRealThread(thread: GlobalActiveThread): Promise<void> {
    selectedEphemeralId.value = null
    selectedChannel.value = null
    selectedThread.value = thread
    await ensureWorkPage()
    if (projects.selected?.id !== thread.projectId) {
      switchingProject.value = true
      try {
        await projects.select(thread.projectId)
      } finally {
        switchingProject.value = false
      }
    }
    feed.showScreen({ kind: 'thread', itemId: thread.itemId })
  }

  async function selectChannel(target: number | typeof GENERAL_CHANNEL_NAME): Promise<void> {
    selectedEphemeralId.value = null
    selectedThread.value = null
    selectedChannel.value = target
    await ensureWorkPage()
    feed.showScreen({ kind: 'channel', channel: target })
  }

  async function selectEphemeral(room: EphemeralRoom): Promise<void> {
    selectedThread.value = null
    selectedChannel.value = null
    selectedEphemeralId.value = room.id
    await ensureWorkPage()
  }

  async function loadAll(autoSelect = false): Promise<void> {
    const [loadedThreads] = await Promise.all([
      listGlobalActiveThreads(),
      ephemeral.loadRooms(),
    ])
    threads.value = loadedThreads
    initialized.value = true
    if (autoSelect && !selectedThread.value && !selectedEphemeralId.value && selectedChannel.value === null) {
      if (ephemeral.rooms.length > 0) {
        selectedEphemeralId.value = ephemeral.rooms[0].id
      } else if (loadedThreads.length > 0) {
        await showRealThread(loadedThreads[0])
      } else {
        await createInstant('chat')
      }
    }
  }

  async function createInstant(kind: 'chat' | 'channel'): Promise<void> {
    const room = await ephemeral.create({
      kind,
      title: kind === 'channel' ? 'Novo canal' : 'Nova thread',
      projectId: null,
      members:
        kind === 'chat'
          ? [{ projectId: null, agentId: 'ember', agentName: 'Ember', avatar: 'ember' }]
          : [],
      isTemporary: false,
      providerId: 'claude',
      model: null,
    })
    selectedThread.value = null
    selectedChannel.value = null
    selectedEphemeralId.value = room.id
    await ensureWorkPage()
  }

  async function discardRoom(room: EphemeralRoom): Promise<void> {
    await ephemeral.discard(room.id)
    if (selectedEphemeralId.value === room.id) {
      selectedEphemeralId.value = null
    }
  }

  async function viewThreadCard(thread: GlobalActiveThread): Promise<void> {
    if (projects.selected?.id !== thread.projectId) {
      await projects.select(thread.projectId)
    }
    backlog.open(thread.itemId)
  }

  function onThreadRenamed(thread: GlobalActiveThread, title: string): void {
    const target = threads.value.find(
      (item) => item.projectId === thread.projectId && item.itemId === thread.itemId,
    )
    if (target) target.title = title
    if (
      selectedThread.value?.projectId === thread.projectId &&
      selectedThread.value?.itemId === thread.itemId
    ) {
      selectedThread.value = { ...selectedThread.value, title }
    }
  }

  async function onThreadStopped(): Promise<void> {
    threads.value = await listGlobalActiveThreads()
  }

  async function onThreadDeleted(thread: GlobalActiveThread): Promise<void> {
    threads.value = threads.value.filter(
      (item) => !(item.projectId === thread.projectId && item.itemId === thread.itemId),
    )
    if (
      selectedThread.value?.projectId === thread.projectId &&
      selectedThread.value?.itemId === thread.itemId
    ) {
      selectedThread.value = null
    }
    threads.value = await listGlobalActiveThreads()
  }

  async function onPromoted(result: PromoteEphemeralResult): Promise<void> {
    selectedEphemeralId.value = null
    await loadAll(false)
    const proj = projects.projects.find((p) => p.id === result.projectId)
    if (!proj) return
    await projects.select(proj.id)
    if (result.channelId) {
      await selectChannel(result.channelId)
    } else if (result.itemId) {
      const promoted = threads.value.find(
        (t) => t.projectId === result.projectId && t.itemId === result.itemId,
      )
      if (promoted) {
        await showRealThread(promoted)
      } else {
        await ensureWorkPage()
        feed.showScreen({ kind: 'thread', itemId: result.itemId })
      }
    }
  }

  return {
    DEFAULT_CATEGORY_ID,
    threads,
    selectedThread,
    selectedThreadKey,
    selectedChannel,
    selectedEphemeralId,
    selectedEphemeralRoom,
    projectFilterId,
    conversion,
    settingsRoomId,
    switchingProject,
    initialized,
    loadAll,
    showRealThread,
    selectChannel,
    selectEphemeral,
    createInstant,
    discardRoom,
    viewThreadCard,
    onThreadRenamed,
    onThreadStopped,
    onThreadDeleted,
    onPromoted,
    categoriesFor,
    getDefaultCategoryName,
    createCategory,
    renameCategory,
    deleteCategory,
    moveChannelToCategory,
  }
})
