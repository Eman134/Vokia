<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiStateGlyph from '../../../ui/UiStateGlyph.vue'
import { agentName } from '../agents'
import AgentPortrait from '../AgentPortrait.vue'
import { useFeed } from '../useFeed'
import ClearConversationButton from './ClearConversationButton.vue'
import { ICON_BUTTON_CLASSES } from './conversationClasses'
import type { ActiveThread } from './useActiveThread'
import type { ScreenTitle } from './useScreenTitle'

// Altura fixa: conversa de agente (retrato, nome e papel) e canal ocupam o mesmo cabeçalho.
const HEADER_CLASSES = 'flex h-9.5 shrink-0 items-center justify-between gap-2.5 border-b border-line px-2.5 md:h-10.5 md:gap-3.5 md:px-3.5'
const PARTICIPANT_PORTRAIT_SIZE = 24
const PARTICIPANTS_SEPARATOR = ', '
const PEOPLE_PATHS = ['M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2', 'M22 21v-2a4 4 0 0 0-3-3.87', 'M16 3.13a4 4 0 0 1 0 7.75']

defineProps<{ active: ActiveThread; title: ScreenTitle; filtersExpanded: boolean }>()
const emit = defineEmits<{ toggleFilters: []; clearFailed: [message: string] }>()

const { t } = useI18n()
const feed = useFeed()
</script>

<template>
  <header :class="HEADER_CLASSES">
    <div class="flex min-w-0 items-center gap-3">
      <div
        v-if="(title.customChannel.value?.members.length ?? 0) > 0"
        class="flex shrink-0 items-center -space-x-1.5"
        :title="title.customChannel.value!.members.map((id) => agentName(id)).join(PARTICIPANTS_SEPARATOR)"
        data-testid="channel-participants-avatars"
      >
        <span v-for="member in title.customChannel.value!.members" :key="member" class="inline-flex">
          <AgentPortrait :who="member" :size="PARTICIPANT_PORTRAIT_SIZE" />
        </span>
      </div>
      <div class="flex min-w-0 items-baseline gap-2">
        <span class="truncate text-lead text-ink" data-testid="conversation-screen">{{ title.label.value }}</span>
        <span
          v-if="feed.screen.kind === 'thread' && active.thread.value?.isTriaging"
          data-testid="thread-triaging-badge"
          class="inline-flex shrink-0 items-center gap-1 rounded-sm bg-accent-soft px-1.5 py-0.5 text-tiny font-medium text-accent"
        >
          <UiStateGlyph state="triage" :size="13" />
          {{ t('team.triagingBadge') }}
        </span>
        <span
          v-if="title.customChannel.value?.archivedAt"
          data-testid="channel-archived-badge"
          class="shrink-0 rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 text-tiny font-medium text-muted"
        >
          {{ t('channels.archivedBadge') }}
        </span>
        <span v-if="title.role.value" class="truncate text-caption text-muted">{{ title.role.value }}</span>
      </div>
    </div>
    <div class="flex shrink-0 items-center gap-3">
      <button
        v-if="active.hasFilters.value"
        type="button"
        :class="[ICON_BUTTON_CLASSES, 'relative', filtersExpanded && 'bg-surface-2 text-ink']"
        :title="t('team.toggleThreadFilters')"
        :aria-label="t('team.toggleThreadFilters')"
        :aria-expanded="filtersExpanded"
        data-testid="thread-filters-toggle"
        @click="emit('toggleFilters')"
      >
        <svg class="size-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path :d="PEOPLE_PATHS[0]" />
          <circle cx="9" cy="7" r="4" />
          <path :d="PEOPLE_PATHS[1]" />
          <path :d="PEOPLE_PATHS[2]" />
        </svg>
        <span v-if="active.hasActiveFilter.value" class="absolute right-1 top-1 size-1.5 rounded-full bg-accent" aria-hidden="true" />
      </button>
      <ClearConversationButton v-if="feed.timeline.length > 0" @failed="emit('clearFailed', $event)" />
    </div>
  </header>
</template>
