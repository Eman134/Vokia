<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { ChevronDown, ChevronRight, Hash } from 'lucide-vue-next'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../../features/channels/channelRouting'
import { useChannels } from '../../features/channels/useChannels'
import { useUnread } from '../../features/channels/useUnread'
import { useAttention } from '../../features/decisions/useAttention'
import { projectColorOf } from '../../features/projects/projectColors'
import ProjectIcon from '../../features/projects/ProjectIcon.vue'
import type { Project } from '../../features/projects/projectsApi'
import { useProjects } from '../../features/projects/useProjects'
import { relativeTime } from '../../features/workHub/sidebar/relativeTime'
import { useSidebarScope } from '../../features/workHub/sidebar/useSidebarScope'
import { useWorkHub } from '../../features/workHub/useWorkHub'
import UiIcon from '../../ui/UiIcon.vue'
import UiUnreadPing from '../../ui/UiUnreadPing.vue'
import { NEEDS_YOU_DOT_CLASSES, ROW_CLASSES } from './sidebarClasses'

const UNREAD_CHANNELS_SECTION = 'unread-channels'

interface UnreadChannelEntry {
  key: string
  projectId: number
  project: Project
  channelId: number
  target: number | typeof GENERAL_CHANNEL_NAME
  name: string
  lastMessageAt: number
  needsYou: boolean
}

defineProps<{ now: number }>()

const { t } = useI18n()
const scope = useSidebarScope()
const unread = useUnread()
const channels = useChannels()
const projects = useProjects()
const attention = useAttention()
const workHub = useWorkHub()

const projectById = computed(() => new Map(projects.projects.map((project) => [project.id, project])))
const open = computed(() => scope.openSections[UNREAD_CHANNELS_SECTION] ?? true)

const entries = computed<UnreadChannelEntry[]>(() => {
  if (!scope.allProjects) return []
  const list: UnreadChannelEntry[] = []
  for (const row of unread.unreadChannels) {
    if (row.projectId === null) continue
    const project = projectById.value.get(row.projectId)
    if (!project) continue
    const parsedId = Number(row.reference)
    const channelId = Number.isFinite(parsedId) ? parsedId : GENERAL_CHANNEL_ID
    const isGeneral = channelId === GENERAL_CHANNEL_ID
    const target: number | typeof GENERAL_CHANNEL_NAME = isGeneral ? GENERAL_CHANNEL_NAME : channelId
    const name = isGeneral
      ? GENERAL_CHANNEL_NAME
      : row.channelName || channels.findById(channelId)?.name || `#${row.reference}`
    list.push({
      key: `${row.projectId}:${channelId}`,
      projectId: row.projectId,
      project,
      channelId,
      target,
      name,
      lastMessageAt: row.lastMessageAt,
      needsYou: attention.channelWaits(row.projectId, channelId),
    })
  }
  return list
})
</script>

<template>
  <section v-if="entries.length > 0" data-testid="sidebar-unread-channels">
    <button
      type="button"
      :class="[ROW_CLASSES, 'pl-1.5 font-semibold text-ink hover:bg-hover']"
      :aria-expanded="open"
      @click="scope.setOpen(UNREAD_CHANNELS_SECTION, !open)"
    >
      <UiIcon :icon="open ? ChevronDown : ChevronRight" :size="12" class="shrink-0 text-muted" />
      <Hash class="size-3.5 shrink-0 text-feature-purple" />
      <span class="min-w-0 truncate">{{ t('sidebar.channels') }}</span>
      <span class="font-normal text-muted" :title="t('sidebar.unreadChannelsAllHint')">{{ t('sidebar.recentAll') }}</span>
    </button>
    <template v-if="open">
      <button
        v-for="entry in entries"
        :key="entry.key"
        type="button"
        data-testid="sidebar-unread-channel"
        :data-project-id="entry.projectId"
        :data-channel="entry.target"
        :class="[ROW_CLASSES, 'font-semibold text-ink hover:bg-hover']"
        :title="`${entry.project.name} · #${entry.name}`"
        @click="workHub.openChannel(entry.target, entry.projectId)"
      >
        <ProjectIcon
          :icon="entry.project.symbol"
          :color="projectColorOf(entry.project)"
          class="size-3.5 shrink-0"
        />
        <span class="min-w-0 flex-1 truncate">{{ entry.name }}</span>
        <span class="flex shrink-0 items-center gap-1.5">
          <span v-if="entry.needsYou" role="img" :class="NEEDS_YOU_DOT_CLASSES" :aria-label="t('sidebar.needsYou')" :title="t('sidebar.needsYou')" />
          <UiUnreadPing v-else :label="t('sidebar.unread')" />
          <span class="min-w-6 text-right text-tiny font-normal tabular-nums text-muted">
            {{ entry.lastMessageAt > 0 ? relativeTime(entry.lastMessageAt, now) : '' }}
          </span>
        </span>
      </button>
    </template>
  </section>
</template>
