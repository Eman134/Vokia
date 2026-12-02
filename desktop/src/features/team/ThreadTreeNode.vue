<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UnreadDot from '../channels/UnreadDot.vue'
import type { UnreadState } from '../channels/unread'
import { useUnread } from '../channels/useUnread'
import { useBacklog } from '../backlog/useBacklog'
import { useRunItem } from '../backlog/useRunItem'
import UiHandLine from '../../ui/UiHandLine.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { HAND_MARK_CLASSES, INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import AgentPortrait from './AgentPortrait.vue'
import type { ThreadCategoryKey, ThreadStatus } from './threadStatus'
import type { ConversationScreen } from './timeline'
import { useFeed } from './useFeed'
import type { TaskThread } from './useThreads'

defineOptions({ name: 'ThreadTreeNode' })

const props = defineProps<{
  thread: TaskThread
  categoryKey: ThreadCategoryKey
}>()

const OPEN_CARD_ICON_PATH = 'M3.5 3.5h9v9h-9z M6 8l1.5 1.5L10.5 6.5'
const OPEN_CARD_ICON_SIZE = 13
const START_THREAD_ICON_PATH = 'M5 3.5l7.5 4.5L5 12.5z'
const THREAD_PORTRAIT_SIZE = 16
const SELECTED_TEXT_CLASSES = 'text-ink-pen'
const UNSELECTED_CLASSES = 'hover:bg-surface-2'
const CHANNEL_MARK_CLASSES = `${HAND_MARK_CLASSES} text-ink-pen! bottom-0.5 left-2 w-[calc(100%-2.75rem)]`
const CHANNEL_CLASSES = `relative flex w-full min-w-0 cursor-pointer items-center overflow-hidden rounded-md py-1 pl-2 pr-7 text-left text-label text-ink ${INK_FOCUS_CLASSES}`
const THREAD_CARD_BUTTON_CLASSES =
  `absolute right-1 top-1/2 grid size-5 -translate-y-1/2 cursor-pointer place-items-center rounded-md text-muted transition-colors duration-150 hover:bg-hover hover:text-ink motion-reduce:transition-none ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const threadDot = computed<Partial<Record<ThreadStatus, { classes: string; label: string }>>>(() => ({
  working: { classes: 'bg-ok motion-safe:animate-pulse', label: t('team.statusRing.working') },
  'needs-you': { classes: 'bg-danger motion-safe:animate-pulse', label: t('team.threads.needsYouDot') },
}))

const feed = useFeed()
const backlog = useBacklog()
const runItem = useRunItem()
const unread = useUnread()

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
const isThreadActive = computed(
  () => runItem.isRunning(props.thread.itemId) || props.thread.status === 'working',
)
</script>

<template>
  <li class="flex flex-col">
    <div class="group relative">
      <button
        type="button"
        :class="[
          CHANNEL_CLASSES,
          'flex items-center gap-1.5',
          runItem.canRun(thread.itemId) && 'pr-12',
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
        <span v-if="shortThreadId(thread)" class="max-w-16 shrink-0 truncate font-mono text-tiny font-semibold text-muted">{{ shortThreadId(thread) }}</span>
        <span class="min-w-0 flex-1 truncate">{{ thread.title }}</span>
        <span
          v-if="thread.subthreads.length > 0"
          class="shrink-0 rounded-sm bg-surface-2 px-1 text-[10px] font-medium text-muted tabular-nums"
          :title="t('team.threads.subthreadCount', { count: thread.subthreads.length })"
        >
          {{ thread.subthreads.length }}
        </span>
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
        v-if="runItem.canRun(thread.itemId) && !isThreadActive"
        type="button"
        :class="[THREAD_CARD_BUTTON_CLASSES, 'right-6 text-ok hover:text-ok']"
        :title="`${t('team.threads.resumeOrCheck')}: ${thread.title}`"
        :aria-label="`${t('team.threads.resumeOrCheck')}: ${thread.title}`"
        @click.stop="void runItem.run(thread.itemId)"
      >
        <UiIcon :path="START_THREAD_ICON_PATH" :size="OPEN_CARD_ICON_SIZE" />
      </button>
      <button
        type="button"
        :class="THREAD_CARD_BUTTON_CLASSES"
        :title="`${t('team.threads.openTask')}: ${thread.title}`"
        :aria-label="`${t('team.threads.openTask')}: ${thread.title}`"
        @click="backlog.open(thread.itemId)"
      >
        <UiIcon :path="OPEN_CARD_ICON_PATH" :size="OPEN_CARD_ICON_SIZE" />
      </button>
    </div>
  </li>
</template>
