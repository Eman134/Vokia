<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import { FOOTER_LINK_CLASSES } from './modelPickerStyle'

defineProps<{ showBackup: boolean; refreshing: boolean }>()
const emit = defineEmits<{ backup: []; manage: []; refresh: [] }>()

const { t } = useI18n()
</script>

<template>
  <footer class="flex flex-wrap items-center justify-between gap-2 border-t border-line bg-surface px-4 py-2.5">
    <div class="flex items-center gap-1.5">
      <button v-if="showBackup" type="button" data-testid="model-selector-backup" :class="FOOTER_LINK_CLASSES" @click="emit('backup')">
        <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <polyline points="17 1 21 5 17 9" />
          <path d="M3 11V9a4 4 0 0 1 4-4h14" />
          <polyline points="7 23 3 19 7 15" />
          <path d="M21 13v2a4 4 0 0 1-4 4H3" />
        </svg>
        <span>{{ t('providers.picker.backupModels') }}</span>
      </button>
      <button type="button" data-testid="model-selector-manage-models" :class="FOOTER_LINK_CLASSES" @click="emit('manage')">
        <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <line x1="4" y1="21" x2="4" y2="14" />
          <line x1="4" y1="10" x2="4" y2="3" />
          <line x1="12" y1="21" x2="12" y2="12" />
          <line x1="12" y1="8" x2="12" y2="3" />
          <line x1="20" y1="21" x2="20" y2="16" />
          <line x1="20" y1="12" x2="20" y2="3" />
          <line x1="1" y1="14" x2="7" y2="14" />
          <line x1="9" y1="8" x2="15" y2="8" />
          <line x1="17" y1="16" x2="23" y2="16" />
        </svg>
        <span>{{ t('providers.picker.manageModels') }}</span>
      </button>
    </div>
    <div class="flex items-center gap-3 text-small">
      <button
        type="button"
        data-testid="model-selector-refresh"
        :disabled="refreshing"
        :class="`cursor-pointer rounded-md px-2 py-1 text-small text-muted hover:bg-hover hover:text-ink disabled:cursor-not-allowed disabled:opacity-40 ${INK_FOCUS_CLASSES}`"
        @click="emit('refresh')"
      >
        {{ refreshing ? t('providers.refreshing') : t('providers.refresh') }}
      </button>
    </div>
  </footer>
</template>
