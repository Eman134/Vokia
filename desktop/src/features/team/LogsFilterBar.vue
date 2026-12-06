<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiButton from '../../ui/UiButton.vue'
import type { LogFilter } from './LogsChannelPanel.vue'
import { useLogs } from './useLogs'

const filter = defineModel<LogFilter>({ required: true })

const { t } = useI18n()
const logs = useLogs()

const FILTERS = computed((): ReadonlyArray<{ id: LogFilter; label: string }> => [
  { id: 'all', label: t('team.logs.filterAll') },
  { id: 'unread', label: t('team.logs.filterUnread') },
  { id: 'error', label: t('team.logs.filterErrors') },
  { id: 'decision', label: t('team.logs.filterDecisions') },
  { id: 'popup', label: t('team.logs.filterPopups') },
])
</script>

<template>
  <div
    class="z-20 flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-line bg-surface px-4 py-2"
    data-testid="logs-filter-bar"
  >
    <div class="flex flex-wrap items-center gap-1" role="group" :aria-label="t('team.logs.filterAria')">
      <button
        v-for="option in FILTERS"
        :key="option.id"
        type="button"
        class="cursor-pointer rounded-full border px-2.5 py-0.5 text-tiny font-medium transition-colors"
        :class="[
          INK_FOCUS_CLASSES,
          filter === option.id
            ? 'border-ink bg-ink text-bg'
            : 'border-line bg-surface text-muted hover:text-ink',
        ]"
        :aria-pressed="filter === option.id"
        :data-testid="`logs-filter-${option.id}`"
        @click="filter = option.id"
      >
        {{ option.label }}
      </button>
    </div>
    <UiButton
      v-if="logs.unreadCount > 0"
      variant="quiet"
      size="sm"
      data-testid="logs-mark-all-read"
      @press="logs.markAllRead()"
    >
      {{ t('team.logs.markAllRead') }}
    </UiButton>
  </div>
</template>
