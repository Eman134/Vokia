<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowUpRight,
  Hash,
  MoreHorizontal,
  Search,
  SquarePen,
  Trash2,
} from 'lucide-vue-next'
import UiHandLine from '../../ui/UiHandLine.vue'
import { HAND_MARK_CLASSES, INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { projectColorOf } from '../projects/projectColors'
import ProjectIcon from '../projects/ProjectIcon.vue'
import { useProjects } from '../projects/useProjects'
import AgentPortrait from '../team/AgentPortrait.vue'
import ThreadActionsModal, { type AnchorPosition } from '../team/ThreadActionsModal.vue'
import type { EphemeralRoom, GlobalActiveThread } from './ephemeral/ephemeralApi'

const THREAD_PORTRAIT_SIZE = 14
const THREAD_MARK_CLASSES = `${HAND_MARK_CLASSES} text-ink-pen! bottom-0.5 left-2 w-[calc(100%-1.5rem)]`
const THREAD_ROW_CLASSES = `relative flex w-full min-w-0 cursor-pointer items-center gap-1.5 overflow-hidden rounded-md py-1 pl-2 pr-7 text-left text-caption text-ink ${INK_FOCUS_CLASSES}`
const MORE_BUTTON_CLASSES =
  `absolute top-1/2 right-1 grid size-5 -translate-y-1/2 cursor-pointer place-items-center rounded-full text-muted transition-opacity duration-150 hover:bg-hover hover:text-ink focus-visible:opacity-100 motion-reduce:transition-none ${INK_FOCUS_CLASSES}`
const MENU_ITEM_CLASSES = `flex w-full cursor-pointer items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-caption font-medium transition-colors duration-150 ${INK_FOCUS_CLASSES} motion-reduce:transition-none`

const { t } = useI18n()
const projects = useProjects()

const props = defineProps<{
  threads: GlobalActiveThread[]
  ephemeralRooms: EphemeralRoom[]
  selectedThreadKey: string | null
  selectedEphemeralId: string | null
  projectFilterId: number | null
}>()

const emit = defineEmits<{
  selectThread: [thread: GlobalActiveThread]
  selectEphemeral: [room: EphemeralRoom]
  createThread: []
  createChannel: []
  promoteRoom: [room: EphemeralRoom]
  discardRoom: [room: EphemeralRoom]
  viewThreadCard: [thread: GlobalActiveThread]
  threadRenamed: [thread: GlobalActiveThread, title: string]
  threadStopped: [thread: GlobalActiveThread]
  threadDeleted: [thread: GlobalActiveThread]
  'update:projectFilterId': [projectId: number | null]
}>()

const search = ref('')
const menuState = ref<{ room: EphemeralRoom; x: number; y: number } | null>(null)
const menuRef = ref<HTMLElement | null>(null)
const menuOpener = ref<HTMLElement | null>(null)
const activeThreadMenu = ref<GlobalActiveThread | null>(null)
const activeThreadAnchor = ref<AnchorPosition | null>(null)
const activeThreadTrigger = ref<HTMLElement | null>(null)

const filteredRooms = computed(() => {
  const q = search.value.trim().toLowerCase()
  return props.ephemeralRooms.filter((r) => {
    if (props.projectFilterId !== null && r.projectId !== props.projectFilterId) return false
    if (!q) return true
    return r.title.toLowerCase().includes(q)
  })
})

const activeCardThreads = computed(() => {
  const q = search.value.trim().toLowerCase()
  return props.threads.filter((t) => {
    if (t.column.toLowerCase() === 'done') return false
    if (props.projectFilterId !== null && t.projectId !== props.projectFilterId) return false
    if (!q) return true
    return (
      t.title.toLowerCase().includes(q) ||
      t.projectName.toLowerCase().includes(q) ||
      t.lastMessagePreview.toLowerCase().includes(q)
    )
  })
})

const projectGroups = computed(() => {
  const map = new Map<
    number,
    {
      projectId: number
      projectName: string
      projectColor: string | null
      threads: GlobalActiveThread[]
    }
  >()
  for (const t of activeCardThreads.value) {
    let group = map.get(t.projectId)
    if (!group) {
      group = {
        projectId: t.projectId,
        projectName: t.projectName,
        projectColor: t.projectColor,
        threads: [],
      }
      map.set(t.projectId, group)
    }
    group.threads.push(t)
  }
  return Array.from(map.values())
})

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

async function openRoomMenu(room: EphemeralRoom, x: number, y: number, opener?: HTMLElement | null): Promise<void> {
  const menuWidth = 176
  const menuHeight = 96
  const clampedX = Math.max(8, Math.min(x, window.innerWidth - menuWidth - 8))
  const clampedY = Math.max(8, Math.min(y, window.innerHeight - menuHeight - 8))
  menuOpener.value = opener ?? (document.activeElement instanceof HTMLElement ? document.activeElement : null)
  menuState.value = { room, x: clampedX, y: clampedY }
  await nextTick()
  menuRef.value?.querySelector<HTMLElement>('[role="menuitem"]')?.focus()
}

function onRoomContextMenu(room: EphemeralRoom, event: MouseEvent): void {
  void openRoomMenu(room, event.clientX, event.clientY, event.currentTarget as HTMLElement | null)
}

function onRoomMoreClick(room: EphemeralRoom, event: MouseEvent): void {
  const target = event.currentTarget as HTMLElement | null
  const rect = target?.getBoundingClientRect()
  if (rect) {
    void openRoomMenu(room, rect.left, rect.bottom + 4, target)
  } else {
    void openRoomMenu(room, event.clientX, event.clientY, target)
  }
}

function closeMenu(restoreFocus = false): void {
  if (!menuState.value) return
  menuState.value = null
  if (restoreFocus) {
    menuOpener.value?.focus()
  }
  menuOpener.value = null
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

function onPromoteFromMenu(): void {
  if (!menuState.value) return
  const room = menuState.value.room
  closeMenu()
  emit('promoteRoom', room)
}

function onDiscardFromMenu(): void {
  if (!menuState.value) return
  const room = menuState.value.room
  closeMenu()
  emit('discardRoom', room)
}

function onGlobalPointerDown(event: PointerEvent): void {
  if (!menuState.value) return
  if (event.target instanceof Node && menuRef.value?.contains(event.target)) return
  closeMenu()
}

function onGlobalKeydown(event: KeyboardEvent): void {
  if (menuState.value && event.key === 'Escape') {
    closeMenu(true)
  }
}

onMounted(() => {
  window.addEventListener('pointerdown', onGlobalPointerDown)
  window.addEventListener('keydown', onGlobalKeydown)
})

onUnmounted(() => {
  window.removeEventListener('pointerdown', onGlobalPointerDown)
  window.removeEventListener('keydown', onGlobalKeydown)
})
</script>

<template>
  <aside class="flex w-full shrink-0 flex-col gap-2 overflow-y-auto border-r border-line bg-surface/50 px-2.5 py-2.5 @2xl/page:w-72">
    <div class="flex items-center gap-1.5">
      <div class="relative min-w-0 flex-1">
        <Search class="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted" />
        <input
          v-model="search"
          type="text"
          :placeholder="t('workHub.searchPlaceholder')"
          class="w-full rounded-md border border-line bg-surface-2 py-1.5 pr-2 pl-8 text-caption text-ink outline-none focus:border-accent"
        />
      </div>
      <button
        type="button"
        :title="t('workHub.newThread')"
        :aria-label="t('workHub.newThread')"
        data-testid="work-hub-new-thread"
        class="inline-flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-md border border-line bg-surface text-muted transition-colors hover:bg-hover hover:text-ink"
        @click="emit('createThread')"
      >
        <SquarePen class="size-3.5" />
      </button>
      <button
        type="button"
        :title="t('workHub.newChannel')"
        :aria-label="t('workHub.newChannel')"
        data-testid="work-hub-new-channel"
        class="inline-flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-md border border-line bg-surface text-muted transition-colors hover:bg-hover hover:text-ink"
        @click="emit('createChannel')"
      >
        <Hash class="size-3.5" />
      </button>
    </div>

    <div v-if="filteredRooms.length > 0" class="flex flex-col gap-0.5 pt-1">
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
            selectedEphemeralId === room.id
              ? 'text-ink-pen'
              : 'text-ink hover:bg-surface-2',
            INK_FOCUS_CLASSES,
          ]"
          @click="emit('selectEphemeral', room)"
        >
          <ProjectIcon
            v-if="projectOf(room.projectId)"
            :icon="projectOf(room.projectId)!.symbol"
            :color="projectColorOf(projectOf(room.projectId)!)"
            class="size-3 shrink-0"
            :title="projectOf(room.projectId)?.name"
          />
          <span class="min-w-0 flex-1 truncate">{{ room.title }}</span>
          <UiHandLine
            v-if="selectedEphemeralId === room.id"
            draw
            :class="THREAD_MARK_CLASSES"
          />
        </button>
        <button
          type="button"
          :aria-label="t('workHub.roomActionsAria')"
          :title="t('workHub.roomActionsAria')"
          aria-haspopup="menu"
          :aria-expanded="menuState?.room.id === room.id"
          :class="[
            'absolute top-1/2 right-1 grid size-5 -translate-y-1/2 cursor-pointer place-items-center rounded-full text-muted transition-opacity duration-150 hover:bg-hover hover:text-ink focus-visible:opacity-100 motion-reduce:transition-none',
            menuState?.room.id === room.id ? 'opacity-100' : 'opacity-0 group-hover:opacity-100',
            INK_FOCUS_CLASSES,
          ]"
          @click.stop="onRoomMoreClick(room, $event)"
        >
          <MoreHorizontal class="size-3.5" />
        </button>
      </div>
    </div>

    <div class="flex flex-col pt-1">
      <template v-for="(group, index) in projectGroups" :key="group.projectId">
        <div
          v-if="index > 0 || filteredRooms.length > 0"
          class="my-2 border-t border-line"
        />
        <div class="mb-1 flex items-center gap-1.5 px-2">
          <ProjectIcon
            v-if="projectOf(group.projectId)"
            :icon="projectOf(group.projectId)!.symbol"
            :color="projectColorOf(projectOf(group.projectId)!)"
            class="size-3 shrink-0"
          />
          <span class="truncate text-tiny font-medium text-muted">{{ group.projectName }}</span>
        </div>

        <ul class="flex flex-col gap-0.5">
          <li v-for="thread in group.threads" :key="threadKey(thread)" class="flex flex-col">
            <div class="group relative" @contextmenu.prevent="openThreadModal(thread, null, $event)">
              <button
                type="button"
                :class="[
                  THREAD_ROW_CLASSES,
                  selectedThreadKey === threadKey(thread) ? 'text-ink-pen' : 'hover:bg-surface-2',
                ]"
                :aria-pressed="selectedThreadKey === threadKey(thread)"
                @click="emit('selectThread', thread)"
              >
                <AgentPortrait
                  v-if="thread.activeAgent"
                  :who="thread.activeAgent"
                  :size="THREAD_PORTRAIT_SIZE"
                  class="shrink-0"
                />
                <span
                  v-if="shortThreadId(thread)"
                  class="max-w-16 shrink-0 truncate font-mono text-tiny font-semibold text-muted"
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
                <UiHandLine
                  v-if="selectedThreadKey === threadKey(thread)"
                  draw
                  :class="THREAD_MARK_CLASSES"
                />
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
      </template>

      <p
        v-if="projectGroups.length === 0 && filteredRooms.length === 0"
        class="px-2 py-8 text-center text-tiny text-faint"
      >
        {{ t('workHub.emptyActiveThreads') }}
      </p>
    </div>

    <Teleport to="body">
      <div
        v-if="menuState"
        ref="menuRef"
        role="menu"
        :style="{ left: `${menuState.x}px`, top: `${menuState.y}px` }"
        class="fixed z-50 flex w-44 flex-col gap-0.5 rounded-md border border-line bg-surface p-1 shadow-paper"
      >
        <button
          type="button"
          role="menuitem"
          :class="[MENU_ITEM_CLASSES, 'text-ink hover:bg-hover [&_svg]:text-muted hover:[&_svg]:text-ink']"
          @click="onPromoteFromMenu"
        >
          <ArrowUpRight class="size-3.5 shrink-0" />
          <span>{{ t('workHub.promote') }}</span>
        </button>
        <hr class="mx-1 my-0.5 border-t border-line" />
        <button
          type="button"
          role="menuitem"
          :class="[MENU_ITEM_CLASSES, 'text-danger hover:bg-danger/10']"
          @click="onDiscardFromMenu"
        >
          <Trash2 class="size-3.5 shrink-0" />
          <span>{{ t('workHub.discard') }}</span>
        </button>
      </div>
    </Teleport>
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
      @view-card="activeThreadMenu && emit('viewThreadCard', activeThreadMenu)"
      @renamed="activeThreadMenu && emit('threadRenamed', activeThreadMenu, $event)"
      @stopped="activeThreadMenu && emit('threadStopped', activeThreadMenu)"
      @deleted="activeThreadMenu && emit('threadDeleted', activeThreadMenu)"
    />
  </aside>
</template>
