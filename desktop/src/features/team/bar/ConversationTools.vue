<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import { GENERAL_CHANNEL_NAME } from '../../channels/channelRouting'
import { useEphemeral } from '../../workHub/ephemeral/useEphemeral'
import { useSidebarThreads, type SidebarEntry } from '../../workHub/sidebar/useSidebarThreads'
import { useWorkHub } from '../../workHub/useWorkHub'
import { useFeed } from '../useFeed'

const QUICK_THREADS_LIMIT = 3

const emit = defineEmits<{ newRequest: [] }>()

const { t } = useI18n()
const navigation = useNavigation()
const feed = useFeed()
const workHub = useWorkHub()
const ephemeral = useEphemeral()
const sidebarThreads = useSidebarThreads()

// Mostra as 3 threads com atividade mais recente (seja do usuário ou do agente, card ou conversa livre).
const quickEntries = computed<SidebarEntry[]>(() =>
  sidebarThreads.entries
    .filter((entry) => entry.status !== 'done')
    .sort((a, b) => b.lastActivityAt - a.lastActivityAt)
    .slice(0, QUICK_THREADS_LIMIT),
)

const generalOpen = computed(
  () => navigation.conversationOpen && feed.screen.kind === 'channel' && feed.screen.channel === GENERAL_CHANNEL_NAME,
)

function isWorking(entry: SidebarEntry): boolean {
  if (entry.kind === 'room') return ephemeral.isSending(entry.room.id)
  return entry.status === 'in-progress'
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
    <template v-if="quickEntries.length > 0">
      <span class="mx-0.5 h-4 w-px shrink-0 bg-line max-md:hidden" aria-hidden="true" />
      <div class="hidden min-w-0 items-center gap-1 overflow-hidden md:flex">
        <button
          v-for="entry in quickEntries"
          :key="entry.key"
          type="button"
          class="inline-flex h-7 max-w-36 min-w-14 shrink cursor-pointer items-center gap-1.5 rounded-full border px-2.5 text-tiny font-medium transition-colors"
          :class="
            entry.current
              ? 'border-ink/25 bg-surface-2 text-ink shadow-seg'
              : entry.unread
                ? 'border-accent/40 bg-surface text-ink font-semibold hover:bg-hover'
                : 'border-line/70 bg-surface/70 text-muted hover:bg-hover hover:text-ink'
          "
          :title="entry.title"
          @click="sidebarThreads.open(entry)"
        >
          <span v-if="entry.unread" class="relative inline-flex size-2 shrink-0 items-center justify-center" aria-hidden="true">
            <span class="absolute inline-flex size-full rounded-full bg-accent/60 opacity-75 motion-safe:animate-ping" />
            <span class="relative inline-flex size-1.5 rounded-full bg-accent" />
          </span>
          <span
            v-else-if="entry.needsYou"
            class="size-1.5 shrink-0 rounded-full bg-danger"
            aria-hidden="true"
          />
          <span
            v-else-if="isWorking(entry)"
            class="size-1.5 shrink-0 rounded-full bg-accent motion-safe:animate-pulse"
            aria-hidden="true"
          />
          <span
            v-else
            class="size-1.5 shrink-0 rounded-full bg-warn"
            aria-hidden="true"
          />
          <span class="truncate">{{ entry.title }}</span>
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
