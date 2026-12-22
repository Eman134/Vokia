<script setup lang="ts">
import RoomActionsMenu from './ephemeral/RoomActionsMenu.vue'
import UiSelectionMark from '../../ui/UiSelectionMark.vue'
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  Check,
  FolderPlus,
  Hash,
  MoreHorizontal,
  Pencil,
  Plus,
  SquarePen,
  Trash2,
  X,
} from 'lucide-vue-next'
import UiIcon from '../../ui/UiIcon.vue'
import UiNotice from '../../ui/UiNotice.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import ChannelDialog from '../channels/ChannelDialog.vue'
import ChannelMenu from '../channels/ChannelMenu.vue'
import { GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import type { Channel } from '../channels/channelsApi'
import UnreadDot from '../channels/UnreadDot.vue'
import type { UnreadState } from '../channels/unread'
import { useChannels } from '../channels/useChannels'
import { useUnread } from '../channels/useUnread'
import { projectColorOf } from '../projects/projectColors'
import ProjectIcon from '../projects/ProjectIcon.vue'
import { useProjects } from '../projects/useProjects'
import AgentPortrait from '../team/AgentPortrait.vue'
import ThreadActionsModal, { type AnchorPosition } from '../team/ThreadActionsModal.vue'
import type { EphemeralRoom, GlobalActiveThread } from './ephemeral/ephemeralApi'
import { useEphemeral } from './ephemeral/useEphemeral'
import { useWorkHub } from './useWorkHub'

type WorkCategoryKey = 'recent' | 'in-progress' | 'in-review' | 'ready' | 'done'

interface ThreadProjectGroup {
  projectId: number
  projectName: string
  projectColor: string | null
  threads: GlobalActiveThread[]
}

interface WorkCategory {
  key: WorkCategoryKey
  label: string
  defaultOpen: boolean
  mixedProjects: boolean
  threads: GlobalActiveThread[]
  projectGroups: ThreadProjectGroup[]
}

interface ChannelGroupView {
  id: string
  name: string
  isDefault: boolean
  channels: Channel[]
}

const RECENT_LIMIT = 5
const CATEGORY_ICON: Record<WorkCategoryKey, string> = {
  recent: 'M8 3.5a4.5 4.5 0 1 0 4.5 4.5A4.5 4.5 0 0 0 8 3.5z M8 5.5v2.7l1.8 1.1',
  'in-progress': 'M4.5 3.5l7 4.5-7 4.5z',
  'in-review': 'M2 8s2.4-4 6-4 6 4 6 4-2.4 4-6 4-6-4-6-4z M8 6.3a1.7 1.7 0 1 0 0 3.4 1.7 1.7 0 0 0 0-3.4z',
  ready: 'M8 3.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9z M6.2 8.2l1.3 1.3 2.5-2.7',
  done: 'M3.5 8.5l3 3 6-6.5',
}
const CATEGORY_COLOR: Record<WorkCategoryKey, string> = {
  recent: 'text-feature-purple',
  'in-progress': 'text-accent',
  'in-review': 'text-warn',
  ready: 'text-project-teal',
  done: 'text-ok',
}

const THREAD_PORTRAIT_SIZE = 14
const THREAD_ROW_CLASSES = `relative flex w-full min-w-0 cursor-pointer items-center gap-1.5 overflow-hidden rounded-md py-1 pl-2 pr-7 text-left text-caption text-ink ${INK_FOCUS_CLASSES}`
const MORE_BUTTON_CLASSES =
  `absolute top-1/2 right-1 grid size-5 -translate-y-1/2 cursor-pointer place-items-center rounded-full text-muted transition-opacity duration-150 hover:bg-hover hover:text-ink focus-visible:opacity-100 motion-reduce:transition-none ${INK_FOCUS_CLASSES}`
const MENU_ITEM_CLASSES = `flex w-full cursor-pointer items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-caption font-medium transition-colors duration-150 ${INK_FOCUS_CLASSES} motion-reduce:transition-none`

const { t } = useI18n()
const projects = useProjects()
const channels = useChannels()
const unread = useUnread()
const ephemeral = useEphemeral()
const workHub = useWorkHub()

const categoryOpenOverrides = ref<Partial<Record<WorkCategoryKey, boolean>>>({})
const channelCatCollapsed = ref<Record<string, boolean>>({})
const showArchivedChannels = ref(false)
const channelDialogOpen = ref(false)
const editingChannel = ref<Channel | undefined>(undefined)
const channelError = ref<string | null>(null)

// Estado para criar/renomear categorias de canais (estilo Discord).
const creatingCategory = ref(false)
const newCategoryName = ref('')
const newCategoryInputRef = ref<HTMLInputElement | null>(null)
const renamingCategoryId = ref<string | null>(null)
const renamingCategoryDraft = ref('')
const renameCategoryInputRef = ref<HTMLInputElement | null>(null)

// Menu de contexto para mover canal entre categorias.
const channelMoveMenu = ref<{ channel: Channel; x: number; y: number } | null>(null)
const channelMoveMenuRef = ref<HTMLElement | null>(null)

// Menus de salas efêmeras e threads.
const roomMenu = ref<InstanceType<typeof RoomActionsMenu>>()
const menuRoomId = ref<string | null>(null)
const activeThreadMenu = ref<GlobalActiveThread | null>(null)
const activeThreadAnchor = ref<AnchorPosition | null>(null)
const activeThreadTrigger = ref<HTMLElement | null>(null)

const currentProjectId = computed(() => projects.selected?.id ?? null)

const channelGroups = computed<ChannelGroupView[]>(() => {
  const pid = currentProjectId.value
  const customCats = workHub.categoriesFor(pid)
  const assignedIds = new Set<number>()
  for (const cat of customCats) {
    for (const id of cat.channelIds) assignedIds.add(id)
  }

  const defaultName = workHub.getDefaultCategoryName(pid, t('team.sidebar.channels'))
  const defaultChannels = channels.channels.filter((c) => !assignedIds.has(c.id))

  const groups: ChannelGroupView[] = [
    {
      id: workHub.DEFAULT_CATEGORY_ID,
      name: defaultName,
      isDefault: true,
      channels: defaultChannels,
    },
  ]

  for (const cat of customCats) {
    groups.push({
      id: cat.id,
      name: cat.name,
      isDefault: false,
      channels: cat.channelIds
        .map((id) => channels.channels.find((c) => c.id === id))
        .filter((c): c is Channel => Boolean(c)),
    })
  }
  return groups
})

const filteredRooms = computed(() =>
  ephemeral.rooms.filter(
    (r) => workHub.projectFilterId === null || r.projectId === workHub.projectFilterId,
  ),
)

const filteredCardThreads = computed(() =>
  workHub.threads.filter(
    (thread) => workHub.projectFilterId === null || thread.projectId === workHub.projectFilterId,
  ),
)

function groupByProject(threads: readonly GlobalActiveThread[]): ThreadProjectGroup[] {
  const map = new Map<number, ThreadProjectGroup>()
  for (const thread of threads) {
    let group = map.get(thread.projectId)
    if (!group) {
      group = {
        projectId: thread.projectId,
        projectName: thread.projectName,
        projectColor: thread.projectColor,
        threads: [],
      }
      map.set(thread.projectId, group)
    }
    group.threads.push(thread)
  }
  return Array.from(map.values())
}

const workCategories = computed<WorkCategory[]>(() => {
  const all = filteredCardThreads.value
  const recent = all
    .filter((thread) => thread.statusGroup !== 'done' && thread.column.toLowerCase() !== 'done')
    .slice()
    .sort((a, b) => b.lastActivityAt - a.lastActivityAt)
    .slice(0, RECENT_LIMIT)

  const inProgress = all.filter((thread) => thread.statusGroup === 'in-progress')
  const inReview = all.filter((thread) => thread.statusGroup === 'in-review')
  const ready = all.filter((thread) => thread.statusGroup === 'ready')
  const done = all.filter(
    (thread) => thread.statusGroup === 'done' || thread.column.toLowerCase() === 'done',
  )

  const categories: WorkCategory[] = [
    {
      key: 'recent',
      label: t('team.threads.categoryRecent'),
      defaultOpen: true,
      mixedProjects: true,
      threads: recent,
      projectGroups: [],
    },
    {
      key: 'in-progress',
      label: t('team.threads.categoryInProgress'),
      defaultOpen: true,
      mixedProjects: false,
      threads: inProgress,
      projectGroups: groupByProject(inProgress),
    },
    {
      key: 'in-review',
      label: t('team.threads.categoryInReview'),
      defaultOpen: true,
      mixedProjects: false,
      threads: inReview,
      projectGroups: groupByProject(inReview),
    },
    {
      key: 'ready',
      label: t('team.threads.categoryReady'),
      defaultOpen: false,
      mixedProjects: false,
      threads: ready,
      projectGroups: groupByProject(ready),
    },
    {
      key: 'done',
      label: t('team.threads.categoryDone'),
      defaultOpen: false,
      mixedProjects: false,
      threads: done,
      projectGroups: groupByProject(done),
    },
  ]

  return categories.filter((category) => category.threads.length > 0)
})

function isChannelCatOpen(id: string): boolean {
  return !channelCatCollapsed.value[id]
}

function toggleChannelCat(id: string): void {
  channelCatCollapsed.value = {
    ...channelCatCollapsed.value,
    [id]: !channelCatCollapsed.value[id],
  }
}

async function startCreateCategory(): Promise<void> {
  creatingCategory.value = true
  newCategoryName.value = ''
  await nextTick()
  newCategoryInputRef.value?.focus()
}

function confirmCreateCategory(): void {
  const name = newCategoryName.value.trim()
  if (name) {
    workHub.createCategory(currentProjectId.value, name)
  }
  creatingCategory.value = false
  newCategoryName.value = ''
}

function cancelCreateCategory(): void {
  creatingCategory.value = false
  newCategoryName.value = ''
}

async function startRenameCategory(group: ChannelGroupView): Promise<void> {
  renamingCategoryId.value = group.id
  renamingCategoryDraft.value = group.name
  await nextTick()
  renameCategoryInputRef.value?.focus()
  renameCategoryInputRef.value?.select()
}

function confirmRenameCategory(): void {
  if (renamingCategoryId.value) {
    workHub.renameCategory(currentProjectId.value, renamingCategoryId.value, renamingCategoryDraft.value)
  }
  renamingCategoryId.value = null
  renamingCategoryDraft.value = ''
}

function cancelRenameCategory(): void {
  renamingCategoryId.value = null
  renamingCategoryDraft.value = ''
}

function onChannelContextMenu(channel: Channel, event: MouseEvent): void {
  if (channelGroups.value.length <= 1) return
  event.preventDefault()
  const menuWidth = 180
  const menuHeight = 140
  channelMoveMenu.value = {
    channel,
    x: Math.max(8, Math.min(event.clientX, window.innerWidth - menuWidth - 8)),
    y: Math.max(8, Math.min(event.clientY, window.innerHeight - menuHeight - 8)),
  }
}

function moveChannelTo(targetCategoryId: string): void {
  if (!channelMoveMenu.value) return
  workHub.moveChannelToCategory(currentProjectId.value, channelMoveMenu.value.channel.id, targetCategoryId)
  channelMoveMenu.value = null
}

function isChannelSelected(target: number | typeof GENERAL_CHANNEL_NAME): boolean {
  return workHub.selectedChannel === target
}

function channelIndicator(target: number | typeof GENERAL_CHANNEL_NAME): UnreadState {
  return isChannelSelected(target) ? 'read' : unread.stateOf({ kind: 'channel', channel: target })
}

function openChannelDialog(channel?: Channel): void {
  editingChannel.value = channel
  channelDialogOpen.value = true
}

function closeChannelDialog(): void {
  channelDialogOpen.value = false
  editingChannel.value = undefined
}

async function removeProjectChannel(channel: Channel): Promise<void> {
  channelError.value = null
  try {
    await channels.remove(channel.id)
    if (workHub.selectedChannel === channel.id) {
      await workHub.selectChannel(GENERAL_CHANNEL_NAME)
    }
  } catch (error) {
    channelError.value = String(error)
  }
}

async function toggleArchiveProjectChannel(channel: Channel, archived: boolean): Promise<void> {
  channelError.value = null
  try {
    await channels.setArchived(channel.id, archived)
    if (archived && workHub.selectedChannel === channel.id) {
      await workHub.selectChannel(GENERAL_CHANNEL_NAME)
    }
  } catch (error) {
    channelError.value = String(error)
  }
}

function onNewChannelClick(): void {
  if (projects.selected) {
    openChannelDialog()
  } else {
    void workHub.createInstant('channel')
  }
}

function isCategoryOpen(category: WorkCategory): boolean {
  const override = categoryOpenOverrides.value[category.key]
  if (override !== undefined) return override
  if (
    workHub.selectedThreadKey &&
    category.threads.some((thread) => threadKey(thread) === workHub.selectedThreadKey)
  ) {
    return true
  }
  return category.defaultOpen
}

function toggleCategory(key: WorkCategoryKey, currentOpen: boolean): void {
  categoryOpenOverrides.value = { ...categoryOpenOverrides.value, [key]: !currentOpen }
}

function threadKey(t: GlobalActiveThread): string {
  return `${t.projectId}:${t.itemId}`
}

function shortThreadId(thread: GlobalActiveThread): string | null {
  const raw = (thread.publicId ?? thread.itemId).trim()
  return raw.length > 0 && raw.length <= 12 ? raw : null
}

function projectOf(projectId: number | null) {
  if (projectId === null) return null
  return projects.projects.find((p) => p.id === projectId) ?? null
}

function statusDotClass(group: GlobalActiveThread['statusGroup']): string | null {
  if (group === 'in-progress') return 'bg-ok motion-safe:animate-pulse'
  if (group === 'in-review') return 'bg-warn'
  if (group === 'ready') return 'bg-project-teal'
  return null
}

function openRoomMenu(room: EphemeralRoom, x: number, y: number, opener: HTMLElement | null): void {
  void roomMenu.value?.open(room, x, y, opener)
}

function onRoomContextMenu(room: EphemeralRoom, event: MouseEvent): void {
  openRoomMenu(room, event.clientX, event.clientY, event.currentTarget as HTMLElement | null)
}

function onRoomMoreClick(room: EphemeralRoom, event: MouseEvent): void {
  const target = event.currentTarget as HTMLElement | null
  const rect = target?.getBoundingClientRect()
  if (rect) {
    openRoomMenu(room, rect.left, rect.bottom + 4, target)
  } else {
    openRoomMenu(room, event.clientX, event.clientY, target)
  }
}

function openThreadModal(
  thread: GlobalActiveThread,
  trigger: EventTarget | null,
  event?: MouseEvent,
): void {
  activeThreadTrigger.value = trigger instanceof HTMLElement ? trigger : null
  if (event?.type === 'contextmenu') {
    activeThreadAnchor.value = { x: event.clientX, y: event.clientY }
  } else if (trigger instanceof HTMLElement) {
    const rect = trigger.getBoundingClientRect()
    activeThreadAnchor.value = { x: rect.left, y: rect.bottom + 4 }
  } else {
    activeThreadAnchor.value = null
  }
  activeThreadMenu.value = thread
}

function closeThreadModal(): void {
  activeThreadMenu.value = null
  activeThreadAnchor.value = null
  activeThreadTrigger.value?.focus()
  activeThreadTrigger.value = null
}

function onGlobalPointerDown(event: PointerEvent): void {
  if (
    channelMoveMenu.value &&
    !(event.target instanceof Node && channelMoveMenuRef.value?.contains(event.target))
  ) {
    channelMoveMenu.value = null
  }
}

function onGlobalKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape') {
    if (channelMoveMenu.value) channelMoveMenu.value = null
    if (creatingCategory.value) cancelCreateCategory()
    if (renamingCategoryId.value) cancelRenameCategory()
  }
}

onMounted(() => {
  window.addEventListener('pointerdown', onGlobalPointerDown)
  window.addEventListener('keydown', onGlobalKeydown)
  if (!workHub.initialized) {
    void workHub.loadAll(false)
  }
})

onUnmounted(() => {
  window.removeEventListener('pointerdown', onGlobalPointerDown)
  window.removeEventListener('keydown', onGlobalKeydown)
})
</script>

<template>
  <div class="flex min-h-0 w-full flex-1 flex-col gap-1.5 overflow-y-auto overflow-x-hidden pr-0.5 [scrollbar-width:thin]">
    <!-- Ações rápidas: nova thread / novo canal / nova categoria -->
    <div class="flex shrink-0 items-center justify-between gap-1 px-1">
      <span class="text-tiny font-semibold uppercase tracking-wider text-faint">Work</span>
      <div class="flex items-center gap-0.5">
        <button
          type="button"
          :title="t('workHub.newThread')"
          :aria-label="t('workHub.newThread')"
          data-testid="work-hub-new-thread"
          :class="`grid size-5.5 cursor-pointer place-items-center rounded-sm text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
          @click="workHub.createInstant('chat')"
        >
          <SquarePen class="size-3.5" />
        </button>
        <button
          type="button"
          :title="t('workHub.newChannel')"
          :aria-label="t('workHub.newChannel')"
          data-testid="work-hub-new-channel"
          :class="`grid size-5.5 cursor-pointer place-items-center rounded-sm text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
          @click="onNewChannelClick"
        >
          <Hash class="size-3.5" />
        </button>
        <button
          v-if="projects.selected"
          type="button"
          title="Nova categoria de canais"
          aria-label="Nova categoria de canais"
          data-testid="work-hub-new-category"
          :class="`grid size-5.5 cursor-pointer place-items-center rounded-sm text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
          @click="startCreateCategory"
        >
          <FolderPlus class="size-3.5" />
        </button>
      </div>
    </div>

    <!-- Input inline para criar nova categoria de canais -->
    <form
      v-if="creatingCategory"
      class="mx-1 flex items-center gap-1 rounded-sm border border-accent bg-surface px-1.5 py-0.5"
      @submit.prevent="confirmCreateCategory"
    >
      <input
        ref="newCategoryInputRef"
        v-model="newCategoryName"
        type="text"
        placeholder="Nome da categoria..."
        class="min-w-0 flex-1 border-0 bg-transparent text-tiny text-ink outline-none placeholder:text-faint"
        @keydown.esc.stop="cancelCreateCategory"
      />
      <button type="submit" class="grid size-4 cursor-pointer place-items-center text-ok hover:opacity-80" title="Criar">
        <Check class="size-3" />
      </button>
      <button type="button" class="grid size-4 cursor-pointer place-items-center text-muted hover:text-ink" title="Cancelar" @click="cancelCreateCategory">
        <X class="size-3" />
      </button>
    </form>

    <!-- Categorias de canais (estilo Discord: renomeáveis e customizáveis) -->
    <div v-if="projects.selected" class="flex flex-col gap-1">
      <div
        v-for="group in channelGroups"
        :key="group.id"
        class="flex flex-col gap-0.5"
      >
        <div class="group/cat flex items-center justify-between gap-1 px-1">
          <form
            v-if="renamingCategoryId === group.id"
            class="flex min-w-0 flex-1 items-center gap-1 rounded-sm border border-accent bg-surface px-1 py-0.5"
            @submit.prevent="confirmRenameCategory"
          >
            <input
              ref="renameCategoryInputRef"
              v-model="renamingCategoryDraft"
              type="text"
              class="min-w-0 flex-1 border-0 bg-transparent text-tiny font-semibold text-ink outline-none"
              @blur="confirmRenameCategory"
              @keydown.esc.stop="cancelRenameCategory"
            />
          </form>
          <button
            v-else
            type="button"
            class="flex min-w-0 flex-1 cursor-pointer items-center gap-1 text-left text-tiny font-semibold uppercase tracking-wide text-muted hover:text-ink"
            :class="INK_FOCUS_CLASSES"
            :aria-expanded="isChannelCatOpen(group.id)"
            @click="toggleChannelCat(group.id)"
            @dblclick.stop="startRenameCategory(group)"
          >
            <span aria-hidden="true">{{ isChannelCatOpen(group.id) ? '▾' : '▸' }}</span>
            <span class="truncate">{{ group.name }}</span>
          </button>

          <div v-if="renamingCategoryId !== group.id" class="flex shrink-0 items-center gap-0.5 opacity-0 transition-opacity group-hover/cat:opacity-100 focus-within:opacity-100">
            <button
              type="button"
              :class="`grid size-4.5 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
              title="Renomear categoria"
              aria-label="Renomear categoria"
              @click.stop="startRenameCategory(group)"
            >
              <Pencil class="size-2.5" />
            </button>
            <button
              v-if="group.isDefault"
              type="button"
              :class="`grid size-4.5 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
              :title="t('team.sidebar.newChannel')"
              :aria-label="t('team.sidebar.newChannel')"
              @click.stop="openChannelDialog()"
            >
              <Plus class="size-3" />
            </button>
            <button
              v-else
              type="button"
              :class="`grid size-4.5 cursor-pointer place-items-center rounded-sm text-muted hover:bg-danger/10 hover:text-danger ${INK_FOCUS_CLASSES}`"
              title="Remover categoria"
              aria-label="Remover categoria"
              @click.stop="workHub.deleteCategory(currentProjectId, group.id)"
            >
              <Trash2 class="size-2.5" />
            </button>
          </div>
        </div>

        <div v-show="isChannelCatOpen(group.id)" class="flex flex-col gap-0.5">
          <button
            v-if="group.isDefault"
            type="button"
            :class="[
              THREAD_ROW_CLASSES,
              isChannelSelected(GENERAL_CHANNEL_NAME) ? 'text-ink-pen' : 'hover:bg-surface-2',
            ]"
            :aria-pressed="isChannelSelected(GENERAL_CHANNEL_NAME)"
            @click="workHub.selectChannel(GENERAL_CHANNEL_NAME)"
          >
            <Hash class="size-3 shrink-0 text-muted" />
            <span class="min-w-0 flex-1 truncate">{{ GENERAL_CHANNEL_NAME }}</span>
            <UnreadDot :state="channelIndicator(GENERAL_CHANNEL_NAME)" class="ml-auto" />
            <UiSelectionMark
              v-if="isChannelSelected(GENERAL_CHANNEL_NAME)" />
          </button>

          <div
            v-for="channel in group.channels"
            :key="channel.id"
            class="group relative"
            @contextmenu="onChannelContextMenu(channel, $event)"
          >
            <button
              type="button"
              :class="[
                THREAD_ROW_CLASSES,
                isChannelSelected(channel.id) ? 'text-ink-pen' : 'hover:bg-surface-2',
              ]"
              :aria-pressed="isChannelSelected(channel.id)"
              @click="workHub.selectChannel(channel.id)"
            >
              <Hash class="size-3 shrink-0 text-muted" />
              <span class="min-w-0 flex-1 truncate">{{ channel.name }}</span>
              <UnreadDot :state="channelIndicator(channel.id)" class="ml-auto" />
              <UiSelectionMark
                v-if="isChannelSelected(channel.id)" />
            </button>
            <ChannelMenu
              :name="channel.name"
              :archived="false"
              @edit="openChannelDialog(channel)"
              @archive="toggleArchiveProjectChannel(channel, true)"
              @remove="removeProjectChannel(channel)"
            />
          </div>
        </div>
      </div>

      <div v-if="channels.archivedChannels.length > 0" class="mt-0.5 flex flex-col gap-0.5">
        <button
          type="button"
          class="flex w-fit cursor-pointer items-center gap-1 px-1.5 text-tiny font-semibold text-faint hover:text-ink"
          :class="INK_FOCUS_CLASSES"
          :aria-expanded="showArchivedChannels"
          @click="showArchivedChannels = !showArchivedChannels"
        >
          <span aria-hidden="true">{{ showArchivedChannels ? '▾' : '▸' }}</span>
          <span>{{ t('team.sidebar.archivedChannels', { count: channels.archivedChannels.length }) }}</span>
        </button>
        <div v-show="showArchivedChannels" class="flex flex-col gap-0.5 pl-1 opacity-75">
          <div
            v-for="channel in channels.archivedChannels"
            :key="channel.id"
            class="group relative"
          >
            <button
              type="button"
              :class="[
                THREAD_ROW_CLASSES,
                isChannelSelected(channel.id) ? 'text-ink-pen' : 'hover:bg-surface-2',
              ]"
              :aria-pressed="isChannelSelected(channel.id)"
              @click="workHub.selectChannel(channel.id)"
            >
              <Hash class="size-3 shrink-0 text-muted" />
              <span class="min-w-0 flex-1 truncate">{{ channel.name }}</span>
              <UiSelectionMark
                v-if="isChannelSelected(channel.id)" />
            </button>
            <ChannelMenu
              :name="channel.name"
              :archived="true"
              @edit="openChannelDialog(channel)"
              @archive="toggleArchiveProjectChannel(channel, false)"
              @remove="removeProjectChannel(channel)"
            />
          </div>
        </div>
      </div>

      <UiNotice v-if="channelError" class="mt-1" :text="channelError" @close="channelError = null" />
    </div>

    <!-- Salas efêmeras -->
    <div v-if="filteredRooms.length > 0" class="flex flex-col gap-0.5 pt-1">
      <div class="my-1 border-t border-line" />
      <div
        v-for="room in filteredRooms"
        :key="room.id"
        class="group relative"
        @contextmenu.prevent="onRoomContextMenu(room, $event)"
      >
        <button
          type="button"
          :class="[
            'relative flex w-full min-w-0 cursor-pointer items-center gap-1.5 overflow-hidden rounded-md py-1 pl-2 pr-7 text-left text-caption transition-colors',
            workHub.selectedEphemeralId === room.id
              ? 'text-ink-pen'
              : 'text-ink hover:bg-surface-2',
            INK_FOCUS_CLASSES,
          ]"
          @click="workHub.selectEphemeral(room)"
        >
          <ProjectIcon
            v-if="projectOf(room.projectId)"
            :icon="projectOf(room.projectId)!.symbol"
            :color="projectColorOf(projectOf(room.projectId)!)"
            class="size-3 shrink-0"
            :title="projectOf(room.projectId)?.name"
          />
          <span class="min-w-0 flex-1 truncate">{{ room.title }}</span>
          <UiSelectionMark
            v-if="workHub.selectedEphemeralId === room.id" />
        </button>
        <button
          type="button"
          :aria-label="t('workHub.roomActionsAria')"
          :title="t('workHub.roomActionsAria')"
          aria-haspopup="menu"
          :aria-expanded="menuRoomId === room.id"
          :class="[
            MORE_BUTTON_CLASSES,
            menuRoomId === room.id ? 'opacity-100' : 'opacity-0 group-hover:opacity-100',
          ]"
          @click.stop="onRoomMoreClick(room, $event)"
        >
          <MoreHorizontal class="size-3.5" />
        </button>
      </div>
    </div>

    <!-- Categorias de threads: Recentes (todos projetos) + status por projeto -->
    <div class="flex flex-col pt-1">
      <div
        v-for="(category, catIndex) in workCategories"
        :key="category.key"
        class="flex flex-col"
      >
        <div
          v-if="catIndex > 0 || filteredRooms.length > 0 || projects.selected"
          class="my-1.5 border-t border-line"
        />
        <button
          type="button"
          class="mb-0.5 flex w-fit cursor-pointer items-center gap-1 px-1 text-tiny font-semibold uppercase tracking-wide text-muted hover:text-ink"
          :class="INK_FOCUS_CLASSES"
          :aria-expanded="isCategoryOpen(category)"
          :aria-controls="`work-hub-cat-${category.key}`"
          :data-testid="`work-hub-toggle-${category.key}`"
          @click="toggleCategory(category.key, isCategoryOpen(category))"
        >
          <span aria-hidden="true">{{ isCategoryOpen(category) ? '▾' : '▸' }}</span>
          <UiIcon :path="CATEGORY_ICON[category.key]" :size="12" :class="['shrink-0', CATEGORY_COLOR[category.key]]" />
          <span>{{ category.label }} ({{ category.threads.length }})</span>
        </button>

        <div v-show="isCategoryOpen(category)" :id="`work-hub-cat-${category.key}`" class="flex flex-col">
          <!-- Recentes: todos os projetos juntos -->
          <ul v-if="category.mixedProjects" class="flex flex-col gap-0.5">
            <li v-for="thread in category.threads" :key="`${category.key}-${threadKey(thread)}`" class="flex flex-col">
              <div class="group relative" @contextmenu.prevent="openThreadModal(thread, null, $event)">
                <button
                  type="button"
                  :class="[
                    THREAD_ROW_CLASSES,
                    workHub.selectedThreadKey === threadKey(thread) ? 'text-ink-pen' : 'hover:bg-surface-2',
                  ]"
                  :aria-pressed="workHub.selectedThreadKey === threadKey(thread)"
                  @click="workHub.showRealThread(thread)"
                >
                  <ProjectIcon
                    v-if="projectOf(thread.projectId)"
                    :icon="projectOf(thread.projectId)!.symbol"
                    :color="projectColorOf(projectOf(thread.projectId)!)"
                    class="size-3 shrink-0"
                    :title="thread.projectName"
                  />
                  <AgentPortrait
                    v-if="thread.activeAgent"
                    :who="thread.activeAgent"
                    :size="THREAD_PORTRAIT_SIZE"
                    class="shrink-0"
                  />
                  <span
                    v-if="shortThreadId(thread)"
                    class="max-w-14 shrink-0 truncate font-mono text-tiny font-semibold text-muted"
                  >
                    {{ shortThreadId(thread) }}
                  </span>
                  <span class="min-w-0 flex-1 truncate">{{ thread.title }}</span>
                  <span
                    v-if="statusDotClass(thread.statusGroup)"
                    class="size-1.5 shrink-0 rounded-full"
                    :class="statusDotClass(thread.statusGroup)"
                    aria-hidden="true"
                  />
                  <UiSelectionMark
                    v-if="workHub.selectedThreadKey === threadKey(thread)" />
                </button>
                <button
                  type="button"
                  data-testid="work-hub-thread-actions-trigger"
                  :aria-label="t('team.threads.actionsAria', { title: thread.title })"
                  :title="t('team.threads.actionsAria', { title: thread.title })"
                  aria-haspopup="dialog"
                  :aria-expanded="activeThreadMenu !== null && threadKey(activeThreadMenu) === threadKey(thread)"
                  :class="[
                    MORE_BUTTON_CLASSES,
                    activeThreadMenu !== null && threadKey(activeThreadMenu) === threadKey(thread)
                      ? 'opacity-100'
                      : 'opacity-0 group-hover:opacity-100',
                  ]"
                  @click.stop="openThreadModal(thread, $event.currentTarget, $event)"
                >
                  <MoreHorizontal class="size-3.5" />
                </button>
              </div>
            </li>
          </ul>

          <!-- Demais categorias: separação por projeto -->
          <template v-else>
            <div
              v-for="(group, groupIndex) in category.projectGroups"
              :key="`${category.key}-${group.projectId}`"
              :class="groupIndex > 0 ? 'mt-1.5' : ''"
            >
              <div class="mb-0.5 flex items-center gap-1.5 px-1.5">
                <ProjectIcon
                  v-if="projectOf(group.projectId)"
                  :icon="projectOf(group.projectId)!.symbol"
                  :color="projectColorOf(projectOf(group.projectId)!)"
                  class="size-3 shrink-0"
                />
                <span class="truncate text-tiny font-medium text-muted">{{ group.projectName }}</span>
              </div>

              <ul class="flex flex-col gap-0.5">
                <li v-for="thread in group.threads" :key="`${category.key}-${threadKey(thread)}`" class="flex flex-col">
                  <div class="group relative" @contextmenu.prevent="openThreadModal(thread, null, $event)">
                    <button
                      type="button"
                      :class="[
                        THREAD_ROW_CLASSES,
                        workHub.selectedThreadKey === threadKey(thread) ? 'text-ink-pen' : 'hover:bg-surface-2',
                      ]"
                      :aria-pressed="workHub.selectedThreadKey === threadKey(thread)"
                      @click="workHub.showRealThread(thread)"
                    >
                      <AgentPortrait
                        v-if="thread.activeAgent"
                        :who="thread.activeAgent"
                        :size="THREAD_PORTRAIT_SIZE"
                        class="shrink-0"
                      />
                      <span
                        v-if="shortThreadId(thread)"
                        class="max-w-14 shrink-0 truncate font-mono text-tiny font-semibold text-muted"
                      >
                        {{ shortThreadId(thread) }}
                      </span>
                      <span class="min-w-0 flex-1 truncate">{{ thread.title }}</span>
                      <span
                        v-if="statusDotClass(thread.statusGroup)"
                        class="size-1.5 shrink-0 rounded-full"
                        :class="statusDotClass(thread.statusGroup)"
                        aria-hidden="true"
                      />
                      <UiSelectionMark
                        v-if="workHub.selectedThreadKey === threadKey(thread)" />
                    </button>
                    <button
                      type="button"
                      data-testid="work-hub-thread-actions-trigger"
                      :aria-label="t('team.threads.actionsAria', { title: thread.title })"
                      :title="t('team.threads.actionsAria', { title: thread.title })"
                      aria-haspopup="dialog"
                      :aria-expanded="activeThreadMenu !== null && threadKey(activeThreadMenu) === threadKey(thread)"
                      :class="[
                        MORE_BUTTON_CLASSES,
                        activeThreadMenu !== null && threadKey(activeThreadMenu) === threadKey(thread)
                          ? 'opacity-100'
                          : 'opacity-0 group-hover:opacity-100',
                      ]"
                      @click.stop="openThreadModal(thread, $event.currentTarget, $event)"
                    >
                      <MoreHorizontal class="size-3.5" />
                    </button>
                  </div>
                </li>
              </ul>
            </div>
          </template>
        </div>
      </div>

      <p
        v-if="workCategories.length === 0 && filteredRooms.length === 0 && !projects.selected"
        class="px-2 py-4 text-center text-tiny text-faint"
      >
        {{ t('workHub.emptyActiveThreads') }}
      </p>
    </div>

    <Teleport to="body">
      <div
        v-if="channelMoveMenu"
        ref="channelMoveMenuRef"
        role="menu"
        :style="{ left: `${channelMoveMenu.x}px`, top: `${channelMoveMenu.y}px` }"
        class="fixed z-50 flex w-48 flex-col gap-0.5 rounded-md border border-line bg-surface p-1 shadow-paper"
      >
        <span class="px-2 py-1 text-tiny font-semibold uppercase tracking-wide text-faint">
          Mover para categoria
        </span>
        <button
          v-for="cat in channelGroups"
          :key="cat.id"
          type="button"
          role="menuitem"
          :class="[MENU_ITEM_CLASSES, 'text-ink hover:bg-hover']"
          @click="moveChannelTo(cat.id)"
        >
          <span class="min-w-0 flex-1 truncate">{{ cat.name }}</span>
        </button>
      </div>
    </Teleport>

    <RoomActionsMenu ref="roomMenu" @toggle="menuRoomId = $event" />
    <ChannelDialog
      v-if="channelDialogOpen"
      :channel="editingChannel"
      @close="closeChannelDialog"
    />
    <ThreadActionsModal
      :open="activeThreadMenu !== null"
      :anchor="activeThreadAnchor"
      :project-id="activeThreadMenu?.projectId ?? null"
      :item-id="activeThreadMenu?.itemId ?? ''"
      :title="activeThreadMenu?.title ?? ''"
      :public-id="activeThreadMenu?.publicId ?? undefined"
      :has-card="true"
      :is-active="activeThreadMenu?.statusGroup === 'in-progress'"
      @close="closeThreadModal"
      @view-card="activeThreadMenu && workHub.viewThreadCard(activeThreadMenu)"
      @renamed="activeThreadMenu && workHub.onThreadRenamed(activeThreadMenu, $event)"
      @stopped="workHub.onThreadStopped()"
      @deleted="activeThreadMenu && workHub.onThreadDeleted(activeThreadMenu)"
    />
  </div>
</template>
