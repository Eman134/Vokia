<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { CodeSelection } from './useCodeSelection'

const ACTION_CLASSES = 'cursor-pointer rounded-sm px-2 py-1 font-medium transition-colors hover:bg-hover'

defineProps<{ selection: CodeSelection }>()
const emit = defineEmits<{ sendToWork: []; createCard: [] }>()

const { t } = useI18n()
</script>

<template>
  <Teleport to="body">
    <!-- mousedown.prevent mantém a seleção do texto viva até o clique na ação. -->
    <div
      data-testid="editor-selection-popover"
      :style="{ left: `${selection.x}px`, top: `${selection.y}px` }"
      class="fixed z-60 flex items-center gap-1 rounded-md border border-line bg-surface p-1 text-tiny shadow-paper"
      @mousedown.prevent
    >
      <button type="button" :class="[ACTION_CLASSES, 'text-ink']" @click="emit('sendToWork')">{{ t('workspaceTree.selection.sendToWork') }}</button>
      <span class="h-3.5 w-px bg-line" aria-hidden="true" />
      <button type="button" :class="[ACTION_CLASSES, 'text-accent']" @click="emit('createCard')">{{ t('workspaceTree.selection.createCard') }}</button>
    </div>
  </Teleport>
</template>
