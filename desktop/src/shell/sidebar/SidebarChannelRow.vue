<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { Hash } from 'lucide-vue-next'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../../features/channels/channelRouting'
import { useUnread } from '../../features/channels/useUnread'
import { useAttention } from '../../features/decisions/useAttention'
import { useFeed } from '../../features/team/useFeed'
import { usePtyTerminals } from '../../features/terminal/usePtyTerminals'
import { useWorkHub } from '../../features/workHub/useWorkHub'
import UiUnreadPing from '../../ui/UiUnreadPing.vue'
import { useNavigation } from '../useNavigation'
import { NEEDS_YOU_DOT_CLASSES, ROW_CLASSES } from './sidebarClasses'

const props = defineProps<{ projectId: number; name: string; target: number | typeof GENERAL_CHANNEL_NAME }>()

const { t } = useI18n()
const navigation = useNavigation()
const feed = useFeed()
const workHub = useWorkHub()
const unread = useUnread()
const attention = useAttention()
const terminals = usePtyTerminals()

const channelId = computed(() => (props.target === GENERAL_CHANNEL_NAME ? GENERAL_CHANNEL_ID : props.target))
const current = computed(() => !terminals.workspaceOpen && navigation.conversationOpen && feed.screen.kind === 'channel' && feed.screen.channel === props.target)
const needsYou = computed(() => attention.channelWaits(props.projectId, channelId.value))
const isUnread = computed(() => unread.isUnread({ projectId: props.projectId, kind: 'channel', reference: String(channelId.value) }))
</script>

<template>
  <button
    type="button"
    data-testid="sidebar-channel"
    :data-channel="target"
    :class="[ROW_CLASSES, current ? 'text-ink-pen' : 'text-ink hover:bg-hover', isUnread && 'font-semibold']"
    :aria-current="current ? 'page' : undefined"
    @click="workHub.openChannel(target)"
  >
    <Hash :class="['size-3 shrink-0', current ? 'text-ink-pen' : 'text-muted']" />
    <span class="min-w-0 flex-1 truncate">{{ name }}</span>
    <span v-if="needsYou" role="img" :class="NEEDS_YOU_DOT_CLASSES" :aria-label="t('sidebar.needsYou')" :title="t('sidebar.needsYou')" />
    <UiUnreadPing v-else-if="isUnread" :label="t('sidebar.unread')" />
  </button>
</template>
