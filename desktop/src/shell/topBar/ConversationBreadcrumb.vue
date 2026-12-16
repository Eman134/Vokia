<script setup lang="ts">
import { ChevronDown } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { GENERAL_CHANNEL_NAME } from '../../features/channels/channelRouting'
import { useChannels } from '../../features/channels/useChannels'
import type { ConversationScreen } from '../../features/team/timeline'
import { useFeed } from '../../features/team/useFeed'
import { useRoster } from '../../features/team/useRoster'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiIcon from '../../ui/UiIcon.vue'
import { CHEVRON_CLASSES, CHEVRON_SIZE, MENU_DIVIDER_CLASSES, MENU_HEADING_CLASSES, MENU_PANEL_CLASSES } from './topBarClasses'
import TopBarMenuItem from './TopBarMenuItem.vue'
import { shortThreadId } from './useConversationLabel'
import { useTopBarPopover } from './useTopBarPopover'

type Thread = { itemId: string; publicId?: string; title: string; status: string }

defineProps<{ label: string; threads: readonly Thread[] }>()

const TRIGGER_CLASSES =
  'group inline-flex max-w-[200px] cursor-pointer items-center gap-1 rounded-sm px-1.5 py-0.5 text-tiny font-medium transition-colors hover:bg-hover hover:text-ink'

const { t } = useI18n()
const feed = useFeed()
const channels = useChannels()
const roster = useRoster()
const menu = useTopBarPopover()

function isChannel(channel: number | typeof GENERAL_CHANNEL_NAME): boolean {
  return feed.screen.kind === 'channel' && feed.screen.channel === channel
}

function show(screen: ConversationScreen): void {
  menu.closeAfter(() => feed.showScreen(screen))
}
</script>

<template>
  <span class="text-graphite-soft max-sm:hidden" aria-hidden="true">›</span>
  <div :ref="menu.root" class="relative min-w-0 max-sm:hidden" @keydown.esc="menu.onEscape">
    <button
      :ref="menu.trigger"
      type="button"
      data-testid="breadcrumb-conversation-trigger"
      :aria-expanded="menu.open.value"
      :aria-label="t('app.topBar.switchConversation')"
      :title="label"
      :class="[TRIGGER_CLASSES, menu.open.value ? 'bg-surface-2 text-ink' : 'text-muted', INK_FOCUS_CLASSES]"
      @click="menu.toggle"
    >
      <span class="truncate">{{ label }}</span>
      <UiIcon :icon="ChevronDown" :size="CHEVRON_SIZE" :class="CHEVRON_CLASSES" />
    </button>
    <div v-if="menu.open.value" role="menu" data-testid="breadcrumb-conversation-menu" :class="[MENU_PANEL_CLASSES, 'left-0 max-h-80 w-64 overflow-y-auto']">
      <p :class="MENU_HEADING_CLASSES">{{ t('team.sidebar.channels') }}</p>
      <TopBarMenuItem :active="isChannel(GENERAL_CHANNEL_NAME)" @select="show({ kind: 'channel', channel: GENERAL_CHANNEL_NAME })">
        <span class="min-w-0 flex-1 truncate">#{{ GENERAL_CHANNEL_NAME }}</span>
      </TopBarMenuItem>
      <TopBarMenuItem v-for="channel in channels.channels" :key="channel.id" :active="isChannel(channel.id)" @select="show({ kind: 'channel', channel: channel.id })">
        <span class="min-w-0 flex-1 truncate">#{{ channel.name }}</span>
      </TopBarMenuItem>
      <template v-if="threads.length > 0">
        <div :class="MENU_DIVIDER_CLASSES" aria-hidden="true" />
        <p :class="MENU_HEADING_CLASSES">{{ t('team.sidebar.threads') }}</p>
        <TopBarMenuItem
          v-for="thread in threads"
          :key="thread.itemId"
          :active="feed.screen.kind === 'thread' && feed.screen.itemId === thread.itemId"
          :dimmed="thread.status === 'done'"
          gap-class="gap-1.5"
          @select="show({ kind: 'thread', itemId: thread.itemId })"
        >
          <span v-if="shortThreadId(thread)" class="shrink-0 font-mono text-tiny font-semibold text-faint">{{ shortThreadId(thread) }}</span>
          <span class="min-w-0 flex-1 truncate">{{ thread.title }}</span>
        </TopBarMenuItem>
      </template>
      <template v-if="roster.agents.length > 0">
        <div :class="MENU_DIVIDER_CLASSES" aria-hidden="true" />
        <p :class="MENU_HEADING_CLASSES">{{ t('team.sidebar.agents') }}</p>
        <TopBarMenuItem
          v-for="agent in roster.agents"
          :key="agent.id"
          :active="feed.screen.kind === 'agent' && feed.screen.agent === agent.id"
          @select="show({ kind: 'agent', agent: agent.id })"
        >
          <span class="min-w-0 flex-1 truncate">@{{ agent.name }}</span>
        </TopBarMenuItem>
      </template>
    </div>
  </div>
</template>
