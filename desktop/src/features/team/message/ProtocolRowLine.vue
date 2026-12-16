<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import ActivityRow from '../ActivityRow.vue'
import type { ActivityRowModel } from '../activitySummary'
import { useBacklog } from '../../backlog/useBacklog'
import { PLAN_READY_ROW_ID } from './useProtocolRow'

defineProps<{ row: ActivityRowModel; itemId?: string }>()

const ARTIFACT_BUTTON_CLASSES =
  'inline-flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted hover:bg-surface-2 hover:text-ink'

const { t } = useI18n()
const backlog = useBacklog()
</script>

<template>
  <ul class="flex min-w-0 max-w-full flex-row items-center gap-1.5 text-caption text-muted">
    <ActivityRow :row="row" class="min-w-0" />
    <button
      v-if="row.id === PLAN_READY_ROW_ID && itemId"
      type="button"
      :class="ARTIFACT_BUTTON_CLASSES"
      :title="t('team.message.viewArtifact')"
      :aria-label="t('team.message.viewArtifact')"
      @click="backlog.open(itemId)"
    >
      <svg viewBox="0 0 20 20" class="size-3.5 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M5.5 3.5h6.2l3.8 3.8v9.2a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1v-12a1 1 0 0 1 1-1Z" />
        <path d="M11.5 3.5v3.8h4" />
        <path d="m8 13.5 4.2-4.2 1.3 1.3-4.2 4.2-1.6.3.3-1.6Z" />
      </svg>
    </button>
  </ul>
</template>
