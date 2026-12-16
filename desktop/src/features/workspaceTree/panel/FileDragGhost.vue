<script setup lang="ts">
import UiIcon from '../../../ui/UiIcon.vue'
import { fileBasename, fileIconSpec } from '../filePresentation'
import { useWorkspaceTree } from '../useWorkspaceTree'

const POINTER_OFFSET_PX = 14

const tree = useWorkspaceTree()
</script>

<template>
  <Teleport to="body">
    <div
      v-if="tree.draggingFilePath && tree.dragPointer"
      data-testid="file-drag-ghost"
      class="pointer-events-none fixed z-[9999] inline-flex max-w-[240px] items-center gap-1.5 rounded-md border bg-surface px-2.5 py-1.5 font-mono text-tiny font-semibold text-ink shadow-paper"
      :class="tree.dragOverComposer ? 'border-ink-pen ring-2 ring-ink-pen/25' : 'border-line'"
      :style="{ left: `${tree.dragPointer.x + POINTER_OFFSET_PX}px`, top: `${tree.dragPointer.y + POINTER_OFFSET_PX}px` }"
    >
      <UiIcon :path="fileIconSpec(tree.draggingFilePath).path" :size="14" :class="['shrink-0', fileIconSpec(tree.draggingFilePath).colorClass]" />
      <span class="truncate">{{ fileBasename(tree.draggingFilePath) }}</span>
      <span v-if="tree.dragOverComposer" class="shrink-0 rounded-sm bg-accent-soft px-1 text-[10px] font-bold text-ink-pen">+</span>
    </div>
  </Teleport>
</template>
