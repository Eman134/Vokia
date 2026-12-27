<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { Hash } from 'lucide-vue-next'
import { projectColorOf } from '../../features/projects/projectColors'
import ProjectIcon from '../../features/projects/ProjectIcon.vue'
import { relativeTime } from '../../features/workHub/sidebar/relativeTime'
import type { SidebarChannelEntry } from '../../features/workHub/sidebar/useSidebarThreads'
import UiUnreadPing from '../../ui/UiUnreadPing.vue'
import { NEEDS_YOU_DOT_CLASSES, ROW_CLASSES, ROW_IN_LIST_CLASSES, ROW_TIME_CLASSES } from './sidebarClasses'

const props = defineProps<{ entry: SidebarChannelEntry; now: number }>()
const emit = defineEmits<{ open: [] }>()

const { t } = useI18n()
const hint = computed(() => `${props.entry.project.name} · #${props.entry.title}`)
</script>

<template>
  <button
    type="button"
    data-testid="sidebar-recent-channel"
    :data-project-id="entry.projectId"
    :data-channel="entry.target"
    :class="[ROW_CLASSES, ROW_IN_LIST_CLASSES, entry.current ? 'text-ink-pen' : 'text-ink hover:bg-hover', entry.unread && 'font-semibold']"
    :aria-current="entry.current ? 'page' : undefined"
    :title="hint"
    @click="emit('open')"
  >
    <span class="flex min-w-0 items-center gap-2">
      <span class="flex min-w-0 flex-1 items-center gap-1">
        <Hash :class="['size-3 shrink-0', entry.current ? 'text-ink-pen' : 'text-muted']" aria-hidden="true" />
        <span class="min-w-0 truncate">{{ entry.title }}</span>
      </span>
      <span class="flex shrink-0 items-center gap-1.5">
        <span v-if="entry.needsYou" role="img" :class="NEEDS_YOU_DOT_CLASSES" :aria-label="t('sidebar.needsYou')" :title="t('sidebar.needsYou')" />
        <UiUnreadPing v-else-if="entry.unread" :label="t('sidebar.unread')" />
        <ProjectIcon :icon="entry.project.symbol" :color="projectColorOf(entry.project)" class="size-3.5 shrink-0" />
      </span>
    </span>
    <span :class="ROW_TIME_CLASSES">
      {{ entry.lastActivityAt > 0 ? relativeTime(entry.lastActivityAt, now) : '' }}
    </span>
  </button>
</template>
