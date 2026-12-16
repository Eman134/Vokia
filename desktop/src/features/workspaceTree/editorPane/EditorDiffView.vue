<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../../ui/pageLayout'
import type { WorkspaceDiffLine } from '../workspaceTreeApi'
import { CODE_SCROLL_CLASSES } from './editorPaneStyle'

const ROW_STYLE: Record<WorkspaceDiffLine['kind'], { className: string; prefix: string }> = {
  add: { className: 'bg-ok-soft text-ink', prefix: '+' },
  del: { className: 'bg-danger/10 text-ink', prefix: '−' },
  hunk: { className: 'bg-surface-2 text-accent', prefix: '@@' },
  ctx: { className: 'text-muted', prefix: ' ' },
}

defineProps<{ lines: readonly WorkspaceDiffLine[] }>()

const { t } = useI18n()
</script>

<template>
  <div :class="`${CODE_SCROLL_CLASSES} ${HIDDEN_SCROLLBAR_CLASSES}`" data-testid="file-modal-diff">
    <div v-if="lines.length === 0" class="flex h-full items-center justify-center p-6 font-sans text-caption text-muted">
      {{ t('workspaceTree.fileModal.noDiff') }}
    </div>
    <template v-else>
      <div v-for="(line, index) in lines" :key="index" :class="ROW_STYLE[line.kind].className" class="flex min-w-max px-3">
        <span class="w-10 shrink-0 pr-2 text-right text-muted/60 select-none">{{ line.oldLine ?? '' }}</span>
        <span class="w-10 shrink-0 pr-3 text-right text-muted/60 select-none">{{ line.newLine ?? '' }}</span>
        <span class="w-5 shrink-0 select-none">{{ ROW_STYLE[line.kind].prefix }}</span>
        <span class="whitespace-pre">{{ line.text }}</span>
      </div>
    </template>
  </div>
</template>
