<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import { GENERAL_CHANNEL_NAME } from '../../channels/channelRouting'
import { useProjects } from '../../projects/useProjects'
import { useWorkHub } from '../../workHub/useWorkHub'
import type { ThreadStatus } from '../threadStatus'
import { useFeed } from '../useFeed'
import { useThreads } from '../useThreads'

const QUICK_THREADS_LIMIT = 3
const STATUS_PRIORITY: Partial<Record<ThreadStatus, number>> = { 'needs-you': 0, working: 1 }
const LOWEST_PRIORITY = 2
const STATUS_DOTS: Partial<Record<ThreadStatus, string>> = {
  working: 'bg-accent motion-safe:animate-pulse',
  'needs-you': 'bg-danger',
  idle: 'bg-warn',
}

const emit = defineEmits<{ newRequest: [] }>()

const { t } = useI18n()
const navigation = useNavigation()
const projects = useProjects()
const feed = useFeed()
const workHub = useWorkHub()
const threads = useThreads()

const priorityOf = (status: ThreadStatus) => STATUS_PRIORITY[status] ?? LOWEST_PRIORITY
const quickThreads = computed(() =>
  [...threads.threads].sort((a, b) => priorityOf(a.status) - priorityOf(b.status) || b.lastActivity - a.lastActivity).slice(0, QUICK_THREADS_LIMIT),
)
const generalOpen = computed(() => navigation.conversationOpen && feed.screen.kind === 'channel' && feed.screen.channel === GENERAL_CHANNEL_NAME)

function isOpen(itemId: string): boolean {
  return navigation.conversationOpen && feed.screen.kind === 'thread' && feed.screen.itemId === itemId
}

function openThread(itemId: string): void {
  if (projects.selected) void workHub.openThread({ projectId: projects.selected.id, itemId })
}
</script>

<template>
  <div class="flex min-w-0 flex-1 items-center gap-1 overflow-hidden" data-testid="action-bar-conversation-tools">
    <span class="mx-0.5 h-4 w-px shrink-0 bg-line" aria-hidden="true" />
    <button
      type="button"
      class="h-7 shrink-0 cursor-pointer rounded-full px-2.5 text-tiny font-medium transition-colors"
      :class="generalOpen ? 'bg-surface-2 text-ink shadow-seg' : 'text-muted hover:bg-hover hover:text-ink'"
      :title="t('team.conversationBar.general')"
      @click="void workHub.openChannel(GENERAL_CHANNEL_NAME)"
    >
      {{ t('team.conversationBar.general') }}
    </button>
    <template v-if="quickThreads.length > 0">
      <span class="mx-0.5 h-4 w-px shrink-0 bg-line max-md:hidden" aria-hidden="true" />
      <div class="hidden min-w-0 items-center gap-1 overflow-hidden md:flex">
        <button
          v-for="thread in quickThreads"
          :key="thread.itemId"
          type="button"
          class="inline-flex h-7 max-w-36 min-w-14 shrink cursor-pointer items-center gap-1.5 rounded-full border px-2.5 text-tiny font-medium transition-colors"
          :class="isOpen(thread.itemId) ? 'border-ink/25 bg-surface-2 text-ink shadow-seg' : 'border-line/70 bg-surface/70 text-muted hover:bg-hover hover:text-ink'"
          :title="thread.title"
          @click="openThread(thread.itemId)"
        >
          <span class="size-1.5 shrink-0 rounded-full" :class="STATUS_DOTS[thread.status] ?? 'bg-ok'" aria-hidden="true" />
          <span class="truncate">{{ thread.title }}</span>
        </button>
      </div>
    </template>
    <span class="mx-0.5 h-4 w-px shrink-0 bg-line" aria-hidden="true" />
    <button
      type="button"
      class="inline-flex h-7 shrink-0 cursor-pointer items-center gap-1 rounded-full border border-ink bg-ink px-2.5 text-tiny font-medium text-bg transition-opacity hover:opacity-90"
      :title="t('team.conversationBar.newRequest')"
      @click="emit('newRequest')"
    >
      + {{ t('team.conversationBar.newRequest') }}
    </button>
  </div>
</template>
