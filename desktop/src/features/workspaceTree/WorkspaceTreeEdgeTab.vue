<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useWorkspaceTree } from './useWorkspaceTree'

const EDGE_Y_KEY = 'vokia.workspaceTree.edgeTabY'
const DEFAULT_Y_PCT = 50
const MIN_Y_PCT = 12
const MAX_Y_PCT = 88
const DRAG_THRESHOLD_PX = 4

function readStoredY(): number {
  try {
    const raw = Number(localStorage.getItem(EDGE_Y_KEY))
    if (Number.isFinite(raw)) return Math.max(MIN_Y_PCT, Math.min(MAX_Y_PCT, raw))
  } catch {
    // Sem acesso ao localStorage.
  }
  return DEFAULT_Y_PCT
}

const { t } = useI18n()
const tree = useWorkspaceTree()
const topPct = ref(readStoredY())
let dragged = false

function onPointerDown(event: PointerEvent): void {
  if (event.button !== 0) return
  const button = event.currentTarget as HTMLElement
  button.setPointerCapture(event.pointerId)
  const startY = event.clientY
  dragged = false

  const onMove = (move: PointerEvent) => {
    if (!dragged && Math.abs(move.clientY - startY) < DRAG_THRESHOLD_PX) return
    dragged = true
    const pct = (move.clientY / Math.max(1, window.innerHeight)) * 100
    topPct.value = Math.max(MIN_Y_PCT, Math.min(MAX_Y_PCT, Math.round(pct * 10) / 10))
  }

  const onEnd = () => {
    button.removeEventListener('pointermove', onMove)
    button.removeEventListener('pointerup', onEnd)
    button.removeEventListener('pointercancel', onEnd)
    if (dragged) {
      try {
        localStorage.setItem(EDGE_Y_KEY, String(topPct.value))
      } catch {
        // Ignora erro de armazenamento.
      }
    }
  }

  button.addEventListener('pointermove', onMove)
  button.addEventListener('pointerup', onEnd)
  button.addEventListener('pointercancel', onEnd)
}

function onClick(): void {
  if (dragged) {
    dragged = false
    return
  }
  tree.toggleOpen()
}
</script>

<template>
  <button
    v-if="tree.available && !tree.visible"
    type="button"
    :aria-label="t('workspaceTree.toggleLabel')"
    :title="t('workspaceTree.toggleLabel')"
    data-testid="workspace-tree-edge-tab"
    :style="{ top: `${topPct}%` }"
    :class="[
      'group fixed right-0 z-35 flex -translate-y-1/2 translate-x-2 cursor-grab active:cursor-grabbing touch-none flex-col items-center gap-1.5 rounded-l-md border border-r-0 border-line bg-surface/85 px-1.5 py-2.5 text-muted opacity-55 shadow-paper backdrop-blur-xs transition-[transform,opacity,background-color,color] duration-150 hover:translate-x-0 hover:bg-surface hover:text-ink hover:opacity-100',
      INK_FOCUS_CLASSES,
    ]"
    @pointerdown="onPointerDown"
    @click="onClick"
  >
    <svg
      viewBox="0 0 16 16"
      class="size-4 shrink-0"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path d="M2 4.5A1.5 1.5 0 0 1 3.5 3h3l1.3 1.5h4.7A1.5 1.5 0 0 1 14 6v6a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 12z" />
    </svg>
    <span
      v-if="tree.changedCount > 0"
      class="inline-flex min-w-4 items-center justify-center rounded-full bg-warn/20 px-1 font-mono text-tiny font-semibold text-warn"
    >
      {{ tree.changedCount }}
    </span>
  </button>
</template>
