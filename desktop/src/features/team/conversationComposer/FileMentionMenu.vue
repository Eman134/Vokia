<script setup lang="ts">
import { Folder } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../../ui/UiIcon.vue'
import { fileIconSpec, splitFileName } from '../../workspaceTree/filePresentation'

defineProps<{ paths: readonly string[] }>()
const emit = defineEmits<{ choose: [path: string] }>()

const FILE_ICON_SIZE = 13
const OPTION_CLASSES =
  'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-small text-ink transition-colors duration-100 hover:bg-surface-2'

const { t } = useI18n()
</script>

<template>
  <div
    role="listbox"
    data-testid="composer-file-mention-menu"
    class="absolute bottom-full left-0 z-50 mb-2 flex w-[22rem] max-w-[calc(100vw-2rem)] flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper"
  >
    <div class="flex items-center justify-between border-b border-line bg-paper/80 px-2.5 py-1.5">
      <span class="text-[11px] font-semibold tracking-tight text-ink">{{ t('team.composer.fileMentionTitle') }}</span>
      <span class="font-mono text-[10px] text-faint tabular-nums">{{ paths.length }}</span>
    </div>
    <div class="flex max-h-60 flex-col gap-0.5 overflow-y-auto p-1">
      <p v-if="paths.length === 0" class="px-2.5 py-3 text-center text-tiny text-muted">{{ t('team.composer.fileMentionEmpty') }}</p>
      <button v-for="path in paths" :key="path" type="button" role="option" :class="OPTION_CLASSES" @mousedown.prevent="emit('choose', path)">
        <Folder v-if="path.endsWith('/')" class="size-3.5 shrink-0 text-accent" />
        <UiIcon v-else :path="fileIconSpec(path).path" :size="FILE_ICON_SIZE" :class="['shrink-0', fileIconSpec(path).colorClass]" />
        <span class="flex min-w-0 flex-1 items-baseline font-mono text-[12px]">
          <span v-if="path.endsWith('/')" class="min-w-0 truncate">{{ path }}</span>
          <template v-else>
            <span class="min-w-0 truncate">{{ splitFileName(path).stem }}</span>
            <span v-if="splitFileName(path).ext" class="shrink-0 text-muted">{{ splitFileName(path).ext }}</span>
          </template>
        </span>
      </button>
    </div>
  </div>
</template>
