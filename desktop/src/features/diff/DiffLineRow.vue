<script setup lang="ts">
import type { WorkspaceDiffLine } from '../workspaceTree/workspaceTreeApi'
import { DIFF_LINE_CLASSES, DIFF_LINE_SIGN } from './page/diffStyle'

const LINE_NUMBER_CLASSES = 'w-10 shrink-0 select-none border-r border-line/40 px-1.5 text-right text-tiny text-faint tabular-nums'

defineProps<{ line: WorkspaceDiffLine; wrap?: boolean }>()
</script>

<template>
  <div :class="['flex items-stretch border-b border-line/30 leading-6', DIFF_LINE_CLASSES[line.kind]]">
    <span :class="LINE_NUMBER_CLASSES">{{ line.oldLine ?? '' }}</span>
    <span :class="LINE_NUMBER_CLASSES">{{ line.newLine ?? '' }}</span>
    <span class="w-5 shrink-0 select-none text-center">{{ DIFF_LINE_SIGN[line.kind] }}</span>
    <span :class="['min-w-0 flex-1 px-2', wrap ? 'whitespace-pre-wrap break-all' : 'whitespace-pre']">{{ line.text }}</span>
    <slot />
  </div>
</template>
