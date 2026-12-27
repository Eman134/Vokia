<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ResizeEdge } from './usePrototypeFrameResize'

// As alças ficam por fora do frame, para não cobrir a barra de rolagem dele, e têm a mesma largura na tela em qualquer zoom.
const HANDLE_PX = 12
const EDGES: ReadonlyArray<{ edge: ResizeEdge; classes: string; markClasses: string }> = [
  { edge: 'right', classes: 'left-full top-0 h-full w-(--handle) cursor-ew-resize', markClasses: 'left-0 top-0 h-full w-0.5' },
  { edge: 'bottom', classes: 'top-full left-0 h-(--handle) w-full cursor-ns-resize', markClasses: 'left-0 top-0 h-0.5 w-full' },
  { edge: 'corner', classes: 'top-full left-full size-(--handle) cursor-nwse-resize', markClasses: 'left-0 top-0 size-full rounded-br-md border-r-2 border-b-2 border-accent bg-transparent!' },
]

const props = defineProps<{ zoom: number; active: boolean }>()
const emit = defineEmits<{ start: [edge: ResizeEdge, event: PointerEvent] }>()

const { t } = useI18n()
const style = computed(() => ({ '--handle': `${HANDLE_PX / props.zoom}px` }))
</script>

<template>
  <div
    v-for="{ edge, classes, markClasses } in EDGES"
    :key="edge"
    data-no-pan
    class="group/handle absolute z-10 touch-none"
    :class="classes"
    :style="style"
    :title="t('prototype.resizeFrame')"
    :data-testid="`prototype-resize-${edge}`"
    @click.stop
    @pointerdown="emit('start', edge, $event)"
  >
    <span class="pointer-events-none absolute bg-accent transition-opacity duration-150 group-hover/handle:opacity-100 motion-reduce:transition-none" :class="[markClasses, active ? 'opacity-100' : 'opacity-0']" />
  </div>
</template>
