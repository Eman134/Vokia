<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { X } from 'lucide-vue-next'
import { useUnread } from '../../features/channels/useUnread'
import { STATUS_LOOKS, THREAD_STATUSES } from '../../features/workHub/sidebar/threadStatuses'
import { useSidebarScope, type SidebarTab } from '../../features/workHub/sidebar/useSidebarScope'
import { useSidebarThreads } from '../../features/workHub/sidebar/useSidebarThreads'
import UiIcon from '../../ui/UiIcon.vue'
import UiSelectionMark from '../../ui/UiSelectionMark.vue'
import UiUnreadPing from '../../ui/UiUnreadPing.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import SidebarFilter from './SidebarFilter.vue'

const CHIP_CLASSES = `inline-flex h-5.5 cursor-pointer items-center gap-1 rounded-full border border-line bg-surface pr-1.5 pl-1.75 text-tiny whitespace-nowrap text-ink transition-colors hover:bg-hover ${INK_FOCUS_CLASSES}`
const TABS: readonly { id: SidebarTab; labelKey: string }[] = [
  { id: 'threads', labelKey: 'sidebar.threads' },
  { id: 'channels', labelKey: 'sidebar.channels' },
]

const { t } = useI18n()
const scope = useSidebarScope()
const unread = useUnread()
const activeStatuses = computed(() => THREAD_STATUSES.filter((status) => scope.statuses.includes(status)))
const threads = useSidebarThreads()
const unreadTabs = computed<Record<SidebarTab, boolean>>(() => ({
  threads: threads.hasUnread,
  channels: scope.project !== null && unread.hasUnreadChannel(scope.project.id),
}))
</script>

<template>
  <div class="relative flex min-h-7 items-center">
    <span v-if="scope.allProjects" data-testid="sidebar-threads-heading" class="inline-flex items-center gap-1.5 px-2 text-caption font-semibold text-ink">
      {{ t('sidebar.threads') }}
      <UiUnreadPing v-if="unreadTabs.threads" :label="t('sidebar.unread')" />
    </span>
    <div v-else class="flex items-center gap-1" role="group" :aria-label="t('sidebar.viewAria')">
      <button
        v-for="tab in TABS"
        :key="tab.id"
        type="button"
        :data-testid="`sidebar-tab-${tab.id}`"
        :class="['relative inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-sm px-2 text-caption transition-colors', scope.tab === tab.id ? 'font-semibold text-ink-pen' : 'text-muted hover:text-ink', INK_FOCUS_CLASSES]"
        :aria-pressed="scope.tab === tab.id"
        @click="scope.tab = tab.id"
      >
        {{ t(tab.labelKey) }}
        <UiUnreadPing v-if="unreadTabs[tab.id]" :label="t('sidebar.unread')" />
        <UiSelectionMark v-if="scope.tab === tab.id" />
      </button>
    </div>
    <span class="flex-1" />
    <SidebarFilter v-if="!scope.showsChannels" />
  </div>
  <div v-if="!scope.showsChannels && activeStatuses.length > 0" class="flex flex-wrap items-center gap-1 px-1 pt-1 pb-1.5" role="group" :aria-label="t('sidebar.filter.active')">
    <button
      v-for="status in activeStatuses"
      :key="status"
      type="button"
      :class="CHIP_CLASSES"
      :aria-label="t('sidebar.filter.remove', { name: t(STATUS_LOOKS[status].labelKey) })"
      @click="scope.toggleStatus(status)"
    >
      <UiIcon :path="STATUS_LOOKS[status].path" :size="11" :class="STATUS_LOOKS[status].colorClass" />
      {{ t(STATUS_LOOKS[status].labelKey) }}
      <X class="size-2.5 text-muted" />
    </button>
    <button
      v-if="activeStatuses.length > 1"
      type="button"
      :class="`h-5.5 cursor-pointer rounded-full px-1.5 text-tiny text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
      @click="scope.clearStatuses"
    >
      {{ t('sidebar.filter.clearAll') }}
    </button>
  </div>
</template>
