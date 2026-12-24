<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { MoreHorizontal } from 'lucide-vue-next'
import { projectColorOf } from '../../features/projects/projectColors'
import ProjectIcon from '../../features/projects/ProjectIcon.vue'
import { agentName } from '../../features/team/agents'
import { relativeTime } from '../../features/workHub/sidebar/relativeTime'
import { STATUS_LOOKS } from '../../features/workHub/sidebar/threadStatuses'
import type { SidebarEntry } from '../../features/workHub/sidebar/useSidebarThreads'
import UiIcon from '../../ui/UiIcon.vue'
import UiSelectionMark from '../../ui/UiSelectionMark.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { NEEDS_YOU_DOT_CLASSES, ROW_CLASSES } from './sidebarClasses'

const STATUS_ICON_SIZE = 13

export interface EntryMenuRequest {
  entry: SidebarEntry
  x: number
  y: number
  opener: HTMLElement | null
}

const props = defineProps<{ entry: SidebarEntry; now: number; menuOpen?: boolean; showProjectIcon?: boolean }>()
const emit = defineEmits<{ open: []; menu: [request: EntryMenuRequest] }>()

const { t } = useI18n()
const moreButton = ref<HTMLElement>()

const look = computed(() => STATUS_LOOKS[props.entry.status])
const actionsLabel = computed(() => t('team.threads.actionsAria', { title: props.entry.title }))
const hint = computed(() => {
  const { entry } = props
  if (entry.kind === 'room') return [entry.title, entry.project?.name].filter(Boolean).join(' · ')
  const { publicId, activeAgent, projectName } = entry.thread
  return [entry.title, publicId, activeAgent && agentName(activeAgent), projectName].filter(Boolean).join(' · ')
})

function openMenuAt(x: number, y: number): void {
  emit('menu', { entry: props.entry, x, y, opener: moreButton.value ?? null })
}

function onMoreClick(): void {
  const rect = moreButton.value?.getBoundingClientRect()
  if (rect) openMenuAt(rect.left, rect.bottom + 4)
}
</script>

<template>
  <div class="group/entry relative" @contextmenu.prevent="openMenuAt($event.clientX, $event.clientY)">
    <button
      type="button"
      data-testid="sidebar-thread"
      :data-thread-key="entry.key"
      :data-status="entry.status"
      :class="[ROW_CLASSES, entry.current ? 'text-ink-pen' : 'text-ink hover:bg-hover', entry.unread && 'font-semibold']"
      :aria-current="entry.current ? 'page' : undefined"
      :title="hint"
      @click="emit('open')"
    >
      <ProjectIcon
        v-if="showProjectIcon && entry.project"
        :icon="entry.project.symbol"
        :color="projectColorOf(entry.project)"
        class="size-3.5 shrink-0"
      />
      <span class="min-w-0 flex-1 truncate">{{ entry.title }}</span>
      <span v-if="entry.needsYou" role="img" :class="NEEDS_YOU_DOT_CLASSES" :aria-label="t('sidebar.needsYou')" :title="t('sidebar.needsYou')" />
      <span class="flex shrink-0 items-center gap-1.5 transition-opacity group-hover/entry:opacity-0 group-focus-within/entry:opacity-0 motion-reduce:transition-none" :class="menuOpen && 'opacity-0'">
        <span v-if="entry.status !== 'chat'" role="img" class="inline-flex" :class="look.colorClass" :aria-label="t(look.labelKey)" :title="t(look.labelKey)">
          <UiIcon :path="look.path" :size="STATUS_ICON_SIZE" />
        </span>
        <span
          v-if="entry.unread && !entry.needsYou"
          role="img"
          data-testid="sidebar-thread-unread-ping"
          class="relative inline-flex size-2 shrink-0 items-center justify-center"
          :aria-label="t('sidebar.unread')"
          :title="t('sidebar.unread')"
        >
          <span class="absolute inline-flex size-full rounded-full bg-accent/60 opacity-75 motion-safe:animate-ping" />
          <span class="relative inline-flex size-1.5 rounded-full bg-accent" />
        </span>
        <span class="min-w-6 text-right text-tiny font-normal tabular-nums text-muted">{{ entry.lastActivityAt > 0 ? relativeTime(entry.lastActivityAt, now) : '' }}</span>
      </span>
      <UiSelectionMark v-if="entry.current" />
    </button>
    <button
      ref="moreButton"
      type="button"
      data-testid="work-hub-thread-actions-trigger"
      :aria-label="actionsLabel"
      :title="actionsLabel"
      :aria-haspopup="entry.kind === 'thread' ? 'dialog' : 'menu'"
      :aria-expanded="menuOpen"
      :class="[
        'absolute top-1/2 right-1.5 grid size-5 -translate-y-1/2 cursor-pointer place-items-center rounded-full text-muted transition-opacity hover:bg-surface-2 hover:text-ink motion-reduce:transition-none',
        menuOpen ? 'opacity-100' : 'opacity-0 group-hover/entry:opacity-100 focus-visible:opacity-100',
        INK_FOCUS_CLASSES,
      ]"
      @click.stop="onMoreClick"
    >
      <MoreHorizontal class="size-3.5" />
    </button>
  </div>
</template>
