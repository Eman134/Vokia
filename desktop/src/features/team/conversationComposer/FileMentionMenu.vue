<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiIcon from '../../../ui/UiIcon.vue'
import { fileIconSpec, splitFileName } from '../../workspaceTree/filePresentation'

defineProps<{ paths: readonly string[] }>()
const emit = defineEmits<{ choose: [path: string] }>()

const FILE_ICON_SIZE = 13
const OPTION_CLASSES =
  'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1 text-left text-small text-ink transition-colors hover:bg-hover'

const { t } = useI18n()
</script>

<template>
  <div
    role="listbox"
    data-testid="composer-file-mention-menu"
    class="absolute bottom-full left-0 z-40 mb-1.5 flex w-72 max-w-full flex-col gap-0.5 rounded-md border border-line bg-surface p-1.5 shadow-paper"
  >
    <p class="px-2 py-0.5 text-[11px] font-semibold uppercase tracking-wide text-faint">{{ t('team.composer.fileMentionTitle') }}</p>
    <p v-if="paths.length === 0" class="px-2 py-1.5 text-tiny text-muted">{{ t('team.composer.fileMentionEmpty') }}</p>
    <button v-for="path in paths" :key="path" type="button" role="option" :class="OPTION_CLASSES" @mousedown.prevent="emit('choose', path)">
      <UiIcon :path="fileIconSpec(path).path" :size="FILE_ICON_SIZE" :class="['shrink-0', fileIconSpec(path).colorClass]" />
      <span class="flex min-w-0 flex-1 items-baseline font-mono text-[12px]">
        <span class="min-w-0 truncate">{{ splitFileName(path).stem }}</span>
        <span v-if="splitFileName(path).ext" class="shrink-0">{{ splitFileName(path).ext }}</span>
      </span>
    </button>
  </div>
</template>
