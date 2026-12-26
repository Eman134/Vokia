<script setup lang="ts">
import { GripVertical } from 'lucide-vue-next'
import { computed } from 'vue'
import UiIcon from '../../ui/UiIcon.vue'
import { usePtyTerminals } from './usePtyTerminals'
import type { TerminalReorder } from './useTerminalReorder'

const FLOATING_PREVIEW_CLASSES =
  'pointer-events-none select-none rotate-2 scale-[1.02] overflow-hidden rounded-sm border border-term-line bg-term-bg text-term-ink shadow-paper ring-1 ring-ink/15'

const props = defineProps<{
  reorder: TerminalReorder
}>()

const pty = usePtyTerminals()

const session = computed(() => props.reorder.draggingSession.value)

const shortDir = computed(() => {
  const raw = session.value?.cwd.trim() ?? ''
  if (!raw) return ''
  const parts = raw.split(/[\\/]/).filter(Boolean)
  return parts.length > 2 ? `~/${parts.slice(-2).join('/')}` : raw
})
</script>

<template>
  <Teleport to="body">
    <div
      v-if="session"
      class="pointer-events-none fixed z-50"
      :style="{
        left: `${reorder.pointer.value.x - reorder.previewSize.value.offsetX}px`,
        top: `${reorder.pointer.value.y - reorder.previewSize.value.offsetY}px`,
        width: `${reorder.previewSize.value.width}px`,
      }"
      aria-hidden="true"
      data-testid="terminal-drag-preview"
    >
      <div :class="FLOATING_PREVIEW_CLASSES">
        <header
          class="flex h-7.5 items-center gap-2 border-b border-term-line bg-term-surface px-2.5 font-mono text-tiny text-term-muted shadow-[inset_0_2px_0_var(--color-ink-pen)]"
        >
          <span class="-ml-1 grid size-5 shrink-0 place-items-center text-term-ink">
            <UiIcon :icon="GripVertical" :size="12" />
          </span>
          <span
            class="size-1.5 shrink-0 rounded-full"
            :class="session.alive ? 'bg-term-ok' : 'bg-term-muted/45'"
          />
          <span class="min-w-0 truncate font-medium text-term-ink">
            {{ pty.displayTitle(session) }}
          </span>
          <span v-if="shortDir" class="max-w-[40%] shrink truncate text-term-muted/70">
            {{ shortDir }}
          </span>
        </header>
        <div class="h-14 bg-term-bg/95" />
      </div>
    </div>
  </Teleport>
</template>
