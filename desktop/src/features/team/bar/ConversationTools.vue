<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import UiStateGlyph from '../../../ui/UiStateGlyph.vue'
import UiUnreadPing from '../../../ui/UiUnreadPing.vue'
import { GENERAL_CHANNEL_NAME } from '../../channels/channelRouting'
import { useSidebarThreads, type SidebarEntry, type SidebarEntryStatus } from '../../workHub/sidebar/useSidebarThreads'
import { useWorkHub } from '../../workHub/useWorkHub'
import { useFeed } from '../useFeed'
import { holdBarExpanded } from './useBarHover'

const QUICK_THREADS_LIMIT = 3
const QUICK_GLYPH_SIZE = 13

const emit = defineEmits<{ newRequest: [] }>()

const { t } = useI18n()
const navigation = useNavigation()
const feed = useFeed()
const workHub = useWorkHub()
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

function statusFor(entry: SidebarEntry): SidebarEntryStatus | null {
  return sidebarThreads.statusOf(entry)
}

function titleFor(entry: SidebarEntry): string {
  const status = statusFor(entry)
  return status ? `${entry.title} · ${status.text}` : entry.title
}

function openGeneral(): void {
  holdBarExpanded()
  void workHub.openChannel(GENERAL_CHANNEL_NAME)
}

function openEntry(entry: SidebarEntry): void {
  holdBarExpanded()
  sidebarThreads.open(entry)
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
      @click="openGeneral"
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
          :title="titleFor(entry)"
          @click="openEntry(entry)"
        >
          <UiUnreadPing v-if="entry.unread && !statusFor(entry)" :label="t('sidebar.unread')" />
          <UiStateGlyph
            v-else-if="statusFor(entry)"
            :state="statusFor(entry)!.visual.glyph"
            :tone="statusFor(entry)!.visual.tone"
            :still="statusFor(entry)!.visual.still"
            :wait-done="statusFor(entry)!.visual.waitDone"
            :wait-total="statusFor(entry)!.visual.waitTotal"
            :size="QUICK_GLYPH_SIZE"
          />
          <span
            v-else
            class="size-1.5 shrink-0 rounded-full bg-muted/60"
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
