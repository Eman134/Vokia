<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ChevronDown, ChevronRight, Pin } from 'lucide-vue-next'
import ThreadActionsModal from '../../features/team/ThreadActionsModal.vue'
import RoomActionsMenu from '../../features/workHub/ephemeral/RoomActionsMenu.vue'
import type { GlobalActiveThread } from '../../features/workHub/ephemeral/ephemeralApi'
import { RECENT_ICON_PATH } from '../../features/workHub/sidebar/threadStatuses'
import { useSidebarScope } from '../../features/workHub/sidebar/useSidebarScope'
import { useSidebarThreads } from '../../features/workHub/sidebar/useSidebarThreads'
import { useWorkHub } from '../../features/workHub/useWorkHub'
import UiIcon from '../../ui/UiIcon.vue'
import { useMinuteClock } from '../../ui/useMinuteClock'
import { ROW_CLASSES, ROW_LIST_CLASSES, SEE_MORE_CLASSES } from './sidebarClasses'
import SidebarDoneSection from './SidebarDoneSection.vue'
import SidebarRecentChannelRow from './SidebarRecentChannelRow.vue'
import SidebarSection from './SidebarSection.vue'
import SidebarThreadRow, { type EntryMenuRequest } from './SidebarThreadRow.vue'

const { t } = useI18n()
const threads = useSidebarThreads()
const scope = useSidebarScope()
const workHub = useWorkHub()
const now = useMinuteClock()
const roomMenu = ref<InstanceType<typeof RoomActionsMenu>>()
const openRoomId = ref<string | null>(null)
const threadMenu = ref<(Omit<EntryMenuRequest, 'entry'> & { key: string; thread: GlobalActiveThread }) | null>(null)

const pinned = computed(() => threads.pinned)
const pinnedExpanded = computed(() => Boolean(scope.expandedSections[pinned.value.id]))
const recent = computed(() => threads.recent)
const recentExpanded = computed(() => Boolean(scope.expandedSections[recent.value.id]))
const openMenuKey = computed(() => threadMenu.value?.key ?? (openRoomId.value ? `room:${openRoomId.value}` : null))

function toggleThreadPin(): void {
  const menu = threadMenu.value
  if (!menu) return
  void workHub.setThreadPinned(menu.key, !workHub.isPinned(menu.key))
}

function onMenu(request: EntryMenuRequest): void {
  const { entry, x, y, opener } = request
  if (entry.kind === 'room') void roomMenu.value?.open(entry.room, x, y, opener)
  else threadMenu.value = { key: entry.key, thread: entry.thread, x, y, opener }
}

function closeThreadMenu(): void {
  const opener = threadMenu.value?.opener
  threadMenu.value = null
  opener?.focus()
}
</script>

<template>
  <section v-if="pinned.total > 0" :class="[ROW_LIST_CLASSES, 'mb-3']" data-testid="sidebar-pinned">
    <button
      type="button"
      :class="[ROW_CLASSES, 'pl-1.5 font-semibold text-ink hover:bg-hover']"
      :aria-expanded="pinned.open"
      @click="scope.setOpen(pinned.id, !pinned.open)"
    >
      <UiIcon :icon="pinned.open ? ChevronDown : ChevronRight" :size="12" class="shrink-0 text-muted" />
      <UiIcon :icon="Pin" :size="13" class="shrink-0 text-accent" />
      <span class="min-w-0 truncate">{{ t('sidebar.pinned') }}</span>
      <span class="font-normal text-muted" :title="t('sidebar.pinnedAllHint')">{{ t('sidebar.pinnedAll') }}</span>
    </button>
    <template v-if="pinned.open">
      <SidebarThreadRow
        v-for="entry in pinned.visible"
        :key="entry.key"
        :entry="entry"
        :now="now"
        :menu-open="openMenuKey === entry.key"
        show-project-icon
        @open="threads.open(entry)"
        @menu="onMenu"
      />
      <button v-if="pinned.hiddenCount > 0 || pinnedExpanded" type="button" :class="SEE_MORE_CLASSES" @click="scope.toggleExpanded(pinned.id)">
        {{ pinnedExpanded ? t('sidebar.showLess') : t('sidebar.seeMore', { count: pinned.hiddenCount }) }}
      </button>
    </template>
  </section>
  <section v-if="recent.total > 0" :class="ROW_LIST_CLASSES" data-testid="sidebar-recent">
    <button
      type="button"
      :class="[ROW_CLASSES, 'pl-1.5 font-semibold text-ink hover:bg-hover']"
      :aria-expanded="recent.open"
      @click="scope.setOpen(recent.id, !recent.open)"
    >
      <UiIcon :icon="recent.open ? ChevronDown : ChevronRight" :size="12" class="shrink-0 text-muted" />
      <UiIcon :path="RECENT_ICON_PATH" :size="13" class="shrink-0 text-feature-purple" />
      <span class="min-w-0 truncate">{{ t('sidebar.recent') }}</span>
      <span class="font-normal text-muted" :title="t('sidebar.recentAllHint')">{{ t('sidebar.recentAll') }}</span>
    </button>
    <template v-if="recent.open">
      <template v-for="entry in recent.visible" :key="entry.key">
        <SidebarRecentChannelRow v-if="entry.kind === 'channel'" :entry="entry" :now="now" @open="threads.open(entry)" />
        <SidebarThreadRow
          v-else
          :entry="entry"
          :now="now"
          :menu-open="openMenuKey === entry.key"
          show-project-icon
          @open="threads.open(entry)"
          @menu="onMenu"
        />
      </template>
      <button v-if="recent.hiddenCount > 0 || recentExpanded" type="button" :class="SEE_MORE_CLASSES" @click="scope.toggleExpanded(recent.id)">
        {{ recentExpanded ? t('sidebar.showLess') : t('sidebar.seeMore', { count: recent.hiddenCount }) }}
      </button>
    </template>
  </section>
  <SidebarSection v-for="section in threads.sections" :key="section.id" :section="section" :now="now" :open-menu-key="openMenuKey" @menu="onMenu" />
  <p v-if="pinned.total === 0 && recent.total === 0 && threads.sections.length === 0 && threads.done.total === 0" class="px-2 py-3 text-caption text-muted">{{ t('sidebar.empty') }}</p>

  <SidebarDoneSection :now="now" :open-menu-key="openMenuKey" @menu="onMenu" />

  <RoomActionsMenu ref="roomMenu" @toggle="openRoomId = $event" />
  <ThreadActionsModal
    :open="threadMenu !== null"
    :anchor="threadMenu"
    :project-id="threadMenu?.thread.projectId ?? null"
    :item-id="threadMenu?.thread.itemId ?? ''"
    :title="threadMenu?.thread.title ?? ''"
    :public-id="threadMenu?.thread.publicId ?? undefined"
    has-card
    can-pin
    :pinned="threadMenu ? workHub.isPinned(threadMenu.key) : false"
    can-conclude
    :concluded="threadMenu?.thread.statusGroup === 'done'"
    @toggle-pin="toggleThreadPin"
    @concluded-changed="workHub.reloadThreads()"
    :is-active="threadMenu?.thread.statusGroup === 'in-progress'"
    @close="closeThreadMenu"
    @view-card="threadMenu && workHub.viewThreadCard(threadMenu.thread)"
    @renamed="threadMenu && workHub.onThreadRenamed(threadMenu.thread, $event)"
    @stopped="workHub.reloadThreads()"
    @deleted="threadMenu && workHub.onThreadDeleted(threadMenu.thread)"
  />
</template>
