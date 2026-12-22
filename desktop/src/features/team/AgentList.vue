<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { categorizeThreads, type ThreadCategoryKey } from './threadStatus'
import { useRoster } from './useRoster'
import { useFeed } from './useFeed'
import { useThreads, type TaskThread } from './useThreads'
import ThreadTreeNode from './ThreadTreeNode.vue'
import AgentRosterPanel from './AgentRosterPanel.vue'
import { useChannels } from '../channels/useChannels'
import { GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import UnreadDot from '../channels/UnreadDot.vue'
import type { UnreadState } from '../channels/unread'
import { useUnread } from '../channels/useUnread'
import type { ConversationScreen } from './timeline'
import type { Channel } from '../channels/channelsApi'
import ChannelDialog from '../channels/ChannelDialog.vue'
import ChannelMenu from '../channels/ChannelMenu.vue'
import { MAX_SIDEBAR_WIDTH, MIN_SIDEBAR_WIDTH, useSidebarResize } from './useSidebarResize'
import { useBacklog } from '../backlog/useBacklog'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiNotice from '../../ui/UiNotice.vue'

const THREAD_CATEGORY_ICON: Record<ThreadCategoryKey, string> = {
  recent: 'M8 3.5a4.5 4.5 0 1 0 4.5 4.5A4.5 4.5 0 0 0 8 3.5z M8 5.5v2.7l1.8 1.1',
  'needs-you': 'M8 2.5l5.5 10.5h-11z M8 6.5v3 M8 11v.4',
  'in-progress': 'M4.5 3.5l7 4.5-7 4.5z',
  'in-review': 'M2 8s2.4-4 6-4 6 4 6 4-2.4 4-6 4-6-4-6-4z M8 6.3a1.7 1.7 0 1 0 0 3.4 1.7 1.7 0 0 0 0-3.4z',
  ready: 'M8 3.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9z M6.2 8.2l1.3 1.3 2.5-2.7',
  done: 'M3.5 8.5l3 3 6-6.5',
}
const THREAD_CATEGORY_COLOR: Record<ThreadCategoryKey, string> = {
  recent: 'text-feature-purple',
  'needs-you': 'text-danger',
  'in-progress': 'text-accent',
  'in-review': 'text-warn',
  ready: 'text-project-teal',
  done: 'text-ok',
}
const PANEL_BASE_CLASSES =
  'relative flex h-full min-h-0 w-full shrink-0 flex-col overflow-hidden border-r border-line px-2 py-2 @max-2xl/page:max-h-[42vh] @max-2xl/page:border-r-0 @max-2xl/page:border-b @2xl/page:max-w-[calc(100%-16rem)]'
// Sem largura escolhida, nasce no mínimo de arrasto (10rem) nas telas menores e cresce junto com a página até o
// padrão de 16rem, em vez de pular de degrau em degrau e roubar espaço da conversa em janela estreita.
const PANEL_DEFAULT_WIDTH_CLASSES = '@2xl/page:w-[clamp(10rem,22cqw,16rem)]'
const PANEL_CUSTOM_WIDTH_CLASSES = '@2xl/page:w-[var(--sidebar-width)]'
const SELECTED_TEXT_CLASSES = 'bg-accent-soft/80 text-ink font-semibold'
const UNSELECTED_CLASSES = 'text-muted hover:bg-hover hover:text-ink'
const CHANNEL_CLASSES = `relative flex w-full min-w-0 cursor-pointer items-center overflow-hidden rounded-md py-1.5 pl-2.5 pr-7 text-left text-label ${INK_FOCUS_CLASSES}`
const { t } = useI18n()
const feed = useFeed()
const roster = useRoster()
const channels = useChannels()
const backlog = useBacklog()
const creating = ref(false)
const editing = ref<Channel | null>(null)
// Abaixo de md a lista vira faixa no topo, recolhida até o usuário abri-la.
const stripCollapsed = ref(true)
const channelError = ref<string | null>(null)
const opener = ref<HTMLElement | null>(null)
const asideRef = ref<HTMLElement | null>(null)
const {
  width: customWidth,
  isResizing,
  startResize,
  resetWidth,
  onResizeKeyDown,
} = useSidebarResize(asideRef)

const threads = useThreads()
const unread = useUnread()
const sidebarTab = ref<'canais' | 'agentes'>('canais')
watch(
  () => feed.screen.kind,
  (kind) => {
    if (kind !== 'all') sidebarTab.value = 'canais'
  },
)
const threadCategories = computed(() => categorizeThreads(threads.threads))
const categoryOpenOverrides = ref<Partial<Record<ThreadCategoryKey, boolean>>>({})
const showArchivedChannels = ref(false)

function hasShownThread(thread: TaskThread): boolean {
  return threadShown(thread.itemId) || thread.subthreads.some(hasShownThread)
}

function isCategoryOpen(category: { key: ThreadCategoryKey; defaultOpen: boolean; items: TaskThread[] }): boolean {
  const override = categoryOpenOverrides.value[category.key]
  if (override !== undefined) return override
  if (category.items.some(hasShownThread)) return true
  return category.defaultOpen
}

function toggleCategory(key: ThreadCategoryKey, currentOpen: boolean): void {
  categoryOpenOverrides.value = { ...categoryOpenOverrides.value, [key]: !currentOpen }
}

// O item aberto já está à vista: a bolinha só aparece nos outros.
function indicatorOf(screen: ConversationScreen, shown: boolean): UnreadState {
  return shown ? 'read' : unread.stateOf(screen)
}

function channelShown(target: number | typeof GENERAL_CHANNEL_NAME): boolean {
  return feed.screen.kind === 'channel' && feed.screen.channel === target
}

function threadShown(itemId: string): boolean {
  return feed.screen.kind === 'thread' && feed.screen.itemId === itemId
}

async function removeChannel(channel: Channel): Promise<void> {
  channelError.value = null
  try {
    await channels.remove(channel.id)
    if (channelShown(channel.id)) {
      feed.showScreen({ kind: 'channel', channel: GENERAL_CHANNEL_NAME })
    }
  } catch (error) {
    channelError.value = String(error)
  }
}

async function toggleArchiveChannel(channel: Channel, archived: boolean): Promise<void> {
  channelError.value = null
  try {
    await channels.setArchived(channel.id, archived)
    if (archived && channelShown(channel.id)) {
      feed.showScreen({ kind: 'channel', channel: GENERAL_CHANNEL_NAME })
    }
  } catch (error) {
    channelError.value = String(error)
  }
}

function toggleStrip(): void {
  stripCollapsed.value = !stripCollapsed.value
}

function openChannelDialog(channel: Channel | null = null): void {
  editing.value = channel
  opener.value = document.activeElement instanceof HTMLElement ? document.activeElement : null
  creating.value = true
}

function closeChannelDialog(): void {
  creating.value = false
  editing.value = null
  opener.value?.focus()
}
</script>

<template>
  <aside
    ref="asideRef"
    :class="[PANEL_BASE_CLASSES, customWidth !== null ? PANEL_CUSTOM_WIDTH_CLASSES : PANEL_DEFAULT_WIDTH_CLASSES]"
    :style="customWidth !== null ? { '--sidebar-width': `${customWidth}px` } : undefined"
  >
    <button
      type="button"
      class="mb-2 flex w-full items-center justify-between text-small font-semibold text-muted @2xl/page:hidden"
      :aria-expanded="!stripCollapsed"
      @click="toggleStrip"
    >
      {{ t('team.sidebar.channelsAndAgents') }}
      <span aria-hidden="true">{{ stripCollapsed ? '▾' : '▴' }}</span>
    </button>
    <div
      role="separator"
      aria-orientation="vertical"
      :aria-label="t('team.sidebar.resizeAria')"
      :aria-valuemin="MIN_SIDEBAR_WIDTH"
      :aria-valuemax="MAX_SIDEBAR_WIDTH"
      :aria-valuenow="customWidth ?? undefined"
      tabindex="0"
      class="group absolute inset-y-0 right-0 z-10 flex w-2 cursor-col-resize touch-none select-none justify-end outline-none @max-2xl/page:hidden focus-visible:bg-accent/15"
      @pointerdown="startResize"
      @dblclick="resetWidth"
      @keydown="onResizeKeyDown"
    >
      <div
        class="h-full w-px transition-colors duration-150"
        :class="isResizing ? 'bg-accent' : 'bg-transparent group-hover:bg-accent/60 group-focus-visible:bg-accent'"
      />
    </div>
    <div :class="['flex min-h-0 flex-1 flex-col', stripCollapsed && '@max-2xl/page:hidden']">
      <div
        role="tablist"
        :aria-label="t('team.sidebar.switchTabsAria')"
        class="mb-2 grid shrink-0 grid-cols-2 gap-1 rounded-md border border-line bg-surface-2 p-0.5"
      >
        <button
          type="button"
          role="tab"
          :aria-selected="sidebarTab === 'canais'"
          class="min-w-0 cursor-pointer truncate rounded-sm px-2 py-1 text-tiny font-semibold transition-colors"
          :class="sidebarTab === 'canais' ? 'bg-surface text-ink shadow-seg' : 'text-muted hover:text-ink'"
          data-testid="sidebar-tab-canais"
          @click="sidebarTab = 'canais'"
        >
          {{ t('team.sidebar.tabChannelsThreads') }}
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="sidebarTab === 'agentes'"
          class="flex min-w-0 cursor-pointer items-center justify-center gap-1.5 rounded-sm px-2 py-1 text-tiny font-semibold transition-colors"
          :class="sidebarTab === 'agentes' ? 'bg-surface text-ink shadow-seg' : 'text-muted hover:text-ink'"
          data-testid="sidebar-tab-agentes"
          @click="sidebarTab = 'agentes'"
        >
          <span class="truncate">{{ t('team.sidebar.tabAgentsCount', { count: roster.agents.length }) }}</span>
        </button>
      </div>
      <div class="min-h-0 flex-1 overflow-y-auto pr-1">
      <template v-if="sidebarTab === 'canais'">
      <div class="mb-1 flex items-center justify-between gap-1.5 px-1">
        <h2 class="text-tiny font-semibold uppercase tracking-wide text-faint">{{ t('team.sidebar.channels') }}</h2>
        <button
          type="button"
          :class="`grid size-5.5 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
          :title="t('team.sidebar.newChannel')"
          :aria-label="t('team.sidebar.newChannel')"
          @click="openChannelDialog()"
        >
          <UiIcon path="M8 3v10M3 8h10" :size="12" />
        </button>
      </div>
      <ul class="mb-1.5 flex flex-col gap-0.5">
        <li>
          <button
            type="button"
            :class="[CHANNEL_CLASSES, channelShown(GENERAL_CHANNEL_NAME) ? SELECTED_TEXT_CLASSES : UNSELECTED_CLASSES]"
            :aria-label="t('team.sidebar.openChannelAria', { name: GENERAL_CHANNEL_NAME })"
            :aria-pressed="channelShown(GENERAL_CHANNEL_NAME)"
            @click="feed.showScreen({ kind: 'channel', channel: GENERAL_CHANNEL_NAME })"
          >
            #{{ GENERAL_CHANNEL_NAME }}
            <UnreadDot
              :state="indicatorOf({ kind: 'channel', channel: GENERAL_CHANNEL_NAME }, channelShown(GENERAL_CHANNEL_NAME))"
              class="ml-auto"
            />
          </button>
        </li>
        <li v-for="channel in channels.channels" :key="channel.id" class="group relative">
          <button
            type="button"
            :class="[CHANNEL_CLASSES, channelShown(channel.id) ? SELECTED_TEXT_CLASSES : UNSELECTED_CLASSES]"
            :aria-label="t('team.sidebar.openChannelAria', { name: channel.name })"
            :aria-pressed="channelShown(channel.id)"
            @click="feed.showScreen({ kind: 'channel', channel: channel.id })"
          >
            #{{ channel.name }}
            <UnreadDot :state="indicatorOf({ kind: 'channel', channel: channel.id }, channelShown(channel.id))" class="ml-auto" />
          </button>
          <ChannelMenu
            :name="channel.name"
            :archived="false"
            @edit="openChannelDialog(channel)"
            @archive="toggleArchiveChannel(channel, true)"
            @remove="removeChannel(channel)"
          />
        </li>
      </ul>
      <div v-if="channels.archivedChannels.length > 0" class="mt-1 flex flex-col gap-1">
        <button
          type="button"
          class="flex w-fit cursor-pointer items-center gap-1 text-tiny font-semibold text-faint hover:text-ink"
          :class="INK_FOCUS_CLASSES"
          :aria-expanded="showArchivedChannels"
          data-testid="archived-channels-toggle"
          @click="showArchivedChannels = !showArchivedChannels"
        >
          <span aria-hidden="true">{{ showArchivedChannels ? '▾' : '▸' }}</span>
          <span>{{ t('team.sidebar.archivedChannels', { count: channels.archivedChannels.length }) }}</span>
        </button>
        <ul v-if="showArchivedChannels" class="flex flex-col gap-0.5 pl-1 opacity-75">
          <li v-for="channel in channels.archivedChannels" :key="channel.id" class="group relative">
            <button
              type="button"
              data-testid="archived-channel-item"
              :class="[CHANNEL_CLASSES, channelShown(channel.id) ? SELECTED_TEXT_CLASSES : UNSELECTED_CLASSES]"
              :aria-label="t('team.sidebar.openChannelAria', { name: channel.name })"
              :aria-pressed="channelShown(channel.id)"
              @click="feed.showScreen({ kind: 'channel', channel: channel.id })"
            >
              #{{ channel.name }}
            </button>
            <ChannelMenu
              :name="channel.name"
              :archived="true"
              @edit="openChannelDialog(channel)"
              @archive="toggleArchiveChannel(channel, false)"
              @remove="removeChannel(channel)"
            />
          </li>
        </ul>
      </div>
      <div class="mt-2 flex flex-col gap-1">
        <h2 class="text-small font-semibold text-muted">{{ t('team.sidebar.threads') }}</h2>
        <p v-if="threadCategories.length === 0" class="text-tiny text-faint">
          {{ t('team.sidebar.threadsEmptyHint') }}
        </p>
        <button
          type="button"
          data-testid="sidebar-new-card-thread"
          :title="t('team.sidebar.newCardThreadHint')"
          :class="[
            'group flex w-full cursor-pointer items-center gap-1.5 rounded-md border border-dashed border-line px-2.5 py-1.5 text-left text-small font-medium text-muted transition-colors hover:border-ink hover:bg-hover hover:text-ink',
            INK_FOCUS_CLASSES,
          ]"
          @click="backlog.startRequest(undefined, { openInTasks: true })"
        >
          <UiIcon path="M8 3v10M3 8h10" :size="13" class="shrink-0 text-faint group-hover:text-ink" />
          <span class="truncate">{{ t('team.sidebar.newCardThread') }}</span>
        </button>
      </div>
      <template v-if="threadCategories.length > 0">
        <div v-for="category in threadCategories" :key="category.key" class="mt-1.5 mb-1.5">
          <button
            type="button"
            class="mb-0.5 flex w-fit cursor-pointer items-center gap-1 text-small font-semibold text-muted hover:text-ink"
            :class="INK_FOCUS_CLASSES"
            :aria-expanded="isCategoryOpen(category)"
            :aria-controls="`threads-${category.key}`"
            :data-testid="`threads-toggle-${category.key}`"
            @click="toggleCategory(category.key, isCategoryOpen(category))"
          >
            <span aria-hidden="true">{{ isCategoryOpen(category) ? '▾' : '▸' }}</span>
            <UiIcon :path="THREAD_CATEGORY_ICON[category.key]" :size="13" :class="['shrink-0', THREAD_CATEGORY_COLOR[category.key]]" />
            <span>{{ category.label }} ({{ category.items.length }})</span>
          </button>
          <ul v-show="isCategoryOpen(category)" :id="`threads-${category.key}`" class="flex flex-col gap-0.5">
            <ThreadTreeNode
              v-for="thread in category.items"
              :key="`${category.key}-${thread.itemId}`"
              :thread="thread"
              :category-key="category.key"
            />
          </ul>
        </div>
      </template>
      <UiNotice v-if="channelError" class="mb-2" :text="channelError" @close="channelError = null" />
      </template>
      <AgentRosterPanel v-else />
      </div>
    </div>
  </aside>
  <ChannelDialog v-if="creating" :key="editing?.id" :channel="editing ?? undefined" @close="closeChannelDialog" />
</template>
