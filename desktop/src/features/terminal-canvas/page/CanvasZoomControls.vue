<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'

const BUTTON_CLASSES = `h-7 cursor-pointer rounded-sm px-2 text-small text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`
const ZOOM_STEP = 0.1
const PERCENT = 100

defineProps<{ scale: number }>()
const emit = defineEmits<{ zoom: [delta: number]; fit: [] }>()

const { t } = useI18n()
</script>

<template>
  <div data-canvas-chrome class="absolute bottom-5 left-5.5 z-15 flex select-none items-center gap-0.5 rounded-sm border border-line bg-surface p-0.5 shadow-paper">
    <button type="button" :class="BUTTON_CLASSES" :aria-label="t('liveCanvas.zoom.out')" data-testid="live-canvas-zoom-out" @click="emit('zoom', -ZOOM_STEP)">−</button>
    <span class="min-w-11 text-center font-mono text-tiny text-muted" data-testid="live-canvas-zoom-level">{{ Math.round(scale * PERCENT) }}%</span>
    <button type="button" :class="BUTTON_CLASSES" :aria-label="t('liveCanvas.zoom.in')" data-testid="live-canvas-zoom-in" @click="emit('zoom', ZOOM_STEP)">+</button>
    <button type="button" :class="BUTTON_CLASSES" data-testid="live-canvas-fit" @click="emit('fit')">{{ t('liveCanvas.zoom.fit') }}</button>
  </div>
</template>
