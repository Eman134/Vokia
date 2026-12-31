<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { MoreHorizontal } from 'lucide-vue-next'
import { projectColorOf } from '../../features/projects/projectColors'
import ProjectIcon from '../../features/projects/ProjectIcon.vue'
import { agentName } from '../../features/team/agents'
import { relativeTime } from '../../features/workHub/sidebar/relativeTime'
import { STATUS_LOOKS } from '../../features/workHub/sidebar/threadStatuses'
import { useSidebarThreads, type SidebarEntry } from '../../features/workHub/sidebar/useSidebarThreads'
import UiIcon from '../../ui/UiIcon.vue'
import UiStateGlyph from '../../ui/UiStateGlyph.vue'
import UiUnreadPing from '../../ui/UiUnreadPing.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { NEEDS_YOU_DOT_CLASSES, ROW_CLASSES, ROW_IN_LIST_CLASSES, ROW_TIME_CLASSES } from './sidebarClasses'

const STATUS_ICON_SIZE = 13
// O horário só some quando os três pontos tomam o lugar dele; foco na linha não basta, senão a aberta fica vazia.
const TIME_SWAP_CLASSES = 'transition-opacity group-hover/entry:opacity-0 group-has-[[aria-haspopup]:focus-visible]/entry:opacity-0 motion-reduce:transition-none'

export interface EntryMenuRequest {
  entry: SidebarEntry
  x: number
  y: number
  opener: HTMLElement | null
}

const props = defineProps<{ entry: SidebarEntry; now: number; menuOpen?: boolean; showProjectIcon?: boolean }>()
const emit = defineEmits<{ open: []; menu: [request: EntryMenuRequest] }>()

const { t } = useI18n()
const threads = useSidebarThreads()
const moreButton = ref<HTMLElement>()

const entryStatus = computed(() => threads.statusOf(props.entry))
const visualState = computed(() => entryStatus.value?.visual ?? null)
const stateText = computed(() => entryStatus.value?.text ?? '')
const look = computed(() => STATUS_LOOKS[props.entry.status])
const actionsLabel = computed(() => t('team.threads.actionsAria', { title: props.entry.title }))
const rowAriaLabel = computed(() => {
  if (stateText.value) return `${props.entry.title} — ${stateText.value}`
  if (props.entry.needsYou) return `${props.entry.title} — ${t('sidebar.needsYou')}`
  if (props.entry.status !== 'chat') return `${props.entry.title} — ${t(look.value.labelKey)}`
  return props.entry.title
})
const hint = computed(() => {
  const { entry } = props
  if (entry.kind === 'room') return [entry.title, stateText.value || undefined, entry.project?.name].filter(Boolean).join(' · ')
  const { publicId, activeAgent, projectName } = entry.thread
  return [entry.title, stateText.value || undefined, publicId, activeAgent && agentName(activeAgent), projectName].filter(Boolean).join(' · ')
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
  <div class="group/entry relative grid grid-cols-subgrid" @contextmenu.prevent="openMenuAt($event.clientX, $event.clientY)">
    <button
      type="button"
      data-testid="sidebar-thread"
      :data-thread-key="entry.key"
      :data-status="entry.status"
      :class="[ROW_CLASSES, ROW_IN_LIST_CLASSES, 'col-span-full', entry.current ? 'text-ink-pen' : 'text-ink hover:bg-hover', entry.unread && 'font-semibold']"
      :aria-current="entry.current ? 'page' : undefined"
      :aria-label="rowAriaLabel"
      :title="hint"
      @click="emit('open')"
    >
      <span class="flex min-w-0 items-center gap-2">
        <span class="min-w-0 flex-1 truncate">{{ entry.title }}</span>
        <span class="flex shrink-0 items-center gap-1.5">
          <span v-if="entry.needsYou" role="img" :class="NEEDS_YOU_DOT_CLASSES" :aria-label="t('sidebar.needsYou')" :title="t('sidebar.needsYou')" />
          <span v-if="entry.status !== 'chat'" role="img" class="inline-flex" :class="look.colorClass" :aria-label="t(look.labelKey)" :title="t(look.labelKey)">
            <UiIcon :path="look.path" :size="STATUS_ICON_SIZE" />
          </span>
          <UiUnreadPing v-if="entry.unread && !entry.needsYou" :label="t('sidebar.unread')" />
          <ProjectIcon
            v-if="showProjectIcon && entry.project"
            :icon="entry.project.symbol"
            :color="projectColorOf(entry.project)"
            class="size-3.5 shrink-0"
          />
        </span>
      </span>
      <span :class="[ROW_TIME_CLASSES, TIME_SWAP_CLASSES, menuOpen && 'opacity-0']">
        <span
          v-if="visualState"
          role="img"
          data-testid="sidebar-thread-working"
          class="flex justify-end"
          :aria-label="stateText"
          :title="stateText"
        >
          <UiStateGlyph
            :state="visualState.glyph"
            :tone="visualState.tone"
            :still="visualState.still"
            :wait-done="visualState.waitDone"
            :wait-total="visualState.waitTotal"
            :size="STATUS_ICON_SIZE"
          />
        </span>
        <template v-else>{{ entry.lastActivityAt > 0 ? relativeTime(entry.lastActivityAt, now) : '' }}</template>
      </span>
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
