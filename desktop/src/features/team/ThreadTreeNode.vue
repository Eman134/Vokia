<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { MoreHorizontal } from 'lucide-vue-next'
import UnreadDot from '../channels/UnreadDot.vue'
import type { UnreadState } from '../channels/unread'
import { useUnread } from '../channels/useUnread'
import { useBacklog } from '../backlog/useBacklog'
import { useRunItem } from '../backlog/useRunItem'
import { useProjects } from '../projects/useProjects'
import UiHandLine from '../../ui/UiHandLine.vue'
import { HAND_MARK_CLASSES, INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import AgentPortrait from './AgentPortrait.vue'
import ThreadActionsModal, { type AnchorPosition } from './ThreadActionsModal.vue'
import type { ThreadCategoryKey, ThreadStatus } from './threadStatus'
import type { ConversationScreen } from './timeline'
import { useFeed } from './useFeed'
import type { TaskThread } from './useThreads'

defineOptions({ name: 'ThreadTreeNode' })

const props = defineProps<{
  thread: TaskThread
  categoryKey: ThreadCategoryKey
}>()

const THREAD_PORTRAIT_SIZE = 14
const SELECTED_TEXT_CLASSES = 'text-ink-pen'
const UNSELECTED_CLASSES = 'hover:bg-surface-2'
const CHANNEL_MARK_CLASSES = `${HAND_MARK_CLASSES} text-ink-pen! bottom-0.5 left-2 w-[calc(100%-1.5rem)]`
const CHANNEL_CLASSES = `relative flex w-full min-w-0 cursor-pointer items-center gap-1.5 overflow-hidden rounded-md py-1 pl-2 pr-7 text-left text-caption text-ink ${INK_FOCUS_CLASSES}`
const MORE_BUTTON_CLASSES =
  `absolute right-1 top-1/2 grid size-5 -translate-y-1/2 cursor-pointer place-items-center rounded-full text-muted transition-opacity duration-150 hover:bg-hover hover:text-ink focus-visible:opacity-100 motion-reduce:transition-none ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const threadDot = computed<Partial<Record<ThreadStatus, { classes: string; label: string }>>>(() => ({
  working: { classes: 'bg-ok motion-safe:animate-pulse', label: t('team.statusRing.working') },
  'needs-you': { classes: 'bg-danger motion-safe:animate-pulse', label: t('team.threads.needsYouDot') },
}))

const feed = useFeed()
const backlog = useBacklog()
const runItem = useRunItem()
const unread = useUnread()
const projects = useProjects()

const menuOpen = ref(false)
const menuAnchor = ref<AnchorPosition | null>(null)
const triggerRef = ref<HTMLButtonElement | null>(null)

function threadShown(itemId: string): boolean {
  return feed.screen.kind === 'thread' && feed.screen.itemId === itemId
}

function indicatorOf(screen: ConversationScreen, shown: boolean): UnreadState {
  return shown ? 'read' : unread.stateOf(screen)
}

function shortThreadId(thread: { itemId: string; publicId?: string }): string | null {
  const raw = (thread.publicId ?? thread.itemId).trim()
  return raw.length > 0 && raw.length <= 12 ? raw : null
}

function collectSubthreadIds(thread: TaskThread): string[] {
  const ids: string[] = []
  for (const sub of thread.subthreads) {
    ids.push(sub.itemId, ...collectSubthreadIds(sub))
  }
  return ids
}

const isThreadActive = computed(
  () => runItem.isRunning(props.thread.itemId) || props.thread.status === 'working',
)
const subthreadIds = computed(() => collectSubthreadIds(props.thread))

function openActions(event?: MouseEvent): void {
  if (event?.type === 'contextmenu') {
    menuAnchor.value = { x: event.clientX, y: event.clientY }
  } else {
    const rect = triggerRef.value?.getBoundingClientRect()
    menuAnchor.value = rect ? { x: rect.left, y: rect.bottom + 4 } : null
  }
  menuOpen.value = true
}

function closeActions(): void {
  menuOpen.value = false
  menuAnchor.value = null
  triggerRef.value?.focus()
}
</script>

<template>
  <li class="flex flex-col">
    <div class="group relative" @contextmenu.prevent="openActions($event)">
      <button
        type="button"
        :class="[
          CHANNEL_CLASSES,
          categoryKey === 'done' && 'text-muted',
          threadShown(thread.itemId) ? SELECTED_TEXT_CLASSES : UNSELECTED_CLASSES,
        ]"
        :aria-label="t('team.threads.openThreadAria', { title: thread.title })"
        :aria-pressed="threadShown(thread.itemId)"
        @click="feed.showScreen({ kind: 'thread', itemId: thread.itemId })"
      >
        <AgentPortrait
          v-if="thread.assignee && categoryKey !== 'done'"
          :who="thread.assignee"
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
          v-if="categoryKey !== 'done' && threadDot[thread.status]"
          class="ml-auto size-1.5 shrink-0 rounded-full"
          :class="threadDot[thread.status]?.classes"
          :title="threadDot[thread.status]?.label"
          role="img"
          :aria-label="threadDot[thread.status]?.label"
        />
        <UnreadDot
          v-if="categoryKey !== 'done'"
          :state="indicatorOf({ kind: 'thread', itemId: thread.itemId }, threadShown(thread.itemId))"
          :class="threadDot[thread.status] ? '' : 'ml-auto'"
        />
        <UiHandLine v-if="threadShown(thread.itemId)" draw :class="CHANNEL_MARK_CLASSES" />
      </button>

      <button
        ref="triggerRef"
        type="button"
        data-testid="thread-actions-trigger"
        :class="[
          MORE_BUTTON_CLASSES,
          menuOpen ? 'opacity-100' : 'opacity-0 group-hover:opacity-100',
        ]"
        :title="t('team.threads.actionsAria', { title: thread.title })"
        :aria-label="t('team.threads.actionsAria', { title: thread.title })"
        aria-haspopup="dialog"
        :aria-expanded="menuOpen"
        @click.stop="openActions($event)"
      >
        <MoreHorizontal class="size-3.5" />
      </button>
    </div>

    <ThreadActionsModal
      :open="menuOpen"
      :anchor="menuAnchor"
      :project-id="projects.selected?.id ?? null"
      :item-id="thread.itemId"
      :title="thread.title"
      :public-id="thread.publicId"
      :has-card="true"
      :is-active="isThreadActive"
      :subthread-ids="subthreadIds"
      @close="closeActions"
      @view-card="backlog.open(thread.itemId)"
    />
  </li>
</template>
