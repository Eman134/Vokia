<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiIcon from '../../../ui/UiIcon.vue'
import type { FileIconSpec } from '../../workspaceTree/filePresentation'

defineProps<{ over: boolean; label: string | null; icon: FileIconSpec | null }>()

const FILE_ICON_SIZE = 13

const { t } = useI18n()
</script>

<template>
  <div
    data-testid="composer-drop-preview"
    class="pointer-events-none absolute -top-9 left-3 z-20 inline-flex items-center gap-1.5 rounded-md border border-dashed border-ink-pen bg-surface px-2.5 py-1 text-tiny font-medium text-ink shadow-paper"
  >
    <UiIcon v-if="icon" :path="icon.path" :size="FILE_ICON_SIZE" :class="['shrink-0', icon.colorClass]" />
    <span>{{ over ? t('team.composer.dropToAttach') : t('team.composer.dropHint') }}</span>
    <span v-if="label" class="max-w-[200px] truncate font-mono font-semibold text-ink-pen">{{ label }}</span>
  </div>
</template>
