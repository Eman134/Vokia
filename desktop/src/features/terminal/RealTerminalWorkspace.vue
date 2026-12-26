<script setup lang="ts">
import { Columns2, LayoutGrid, Maximize2, Plus } from 'lucide-vue-next'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../ui/UiIcon.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import PtyTerminalPane from './PtyTerminalPane.vue'
import TerminalDragPreview from './TerminalDragPreview.vue'
import TerminalDropGhost from './TerminalDropGhost.vue'
import { usePtyTerminals } from './usePtyTerminals'
import { useTerminalReorder } from './useTerminalReorder'

const LAYOUT_MODES = [
  { mode: 'auto', labelKey: 'terminal.workspace.layoutAuto', icon: LayoutGrid },
  { mode: 'columns', labelKey: 'terminal.workspace.layoutColumns', icon: Columns2 },
] as const
const SEGMENT_BUTTON_CLASSES = `grid size-6 shrink-0 cursor-pointer place-items-center rounded-sm transition-colors ${INK_FOCUS_CLASSES}`

// No panel o cabeçalho é daqui; em tela cheia as ações ficam na barra superior.
const props = defineProps<{ inPanel: boolean }>()

const { t } = useI18n()
const pty = usePtyTerminals()
const reorder = useTerminalReorder(
  () => pty.attachedSessions,
  (fromId, toId) => pty.reorderSessions(fromId, toId),
)
const canReorder = computed(() => pty.zoomedId === null && pty.attachedSessions.length > 1)
const gridClasses = computed(() => {
  if (pty.zoomedId !== null) {
    return 'grid-cols-1 grid-rows-1'
  }
  const n = pty.attachedSessions.length
  if (pty.layoutMode === 'columns') {
    if (n <= 1) return 'grid-cols-1 grid-rows-1'
    if (n === 2) return 'grid-cols-1 grid-rows-2 @xl:grid-cols-2 @xl:grid-rows-1'
    if (n === 3) return 'grid-cols-1 grid-rows-3 @xl:grid-cols-2 @xl:grid-rows-2 @4xl:grid-cols-3 @4xl:grid-rows-1'
    return 'grid-cols-1 @xl:grid-cols-2 @5xl:grid-cols-4 @5xl:grid-rows-1'
  }
  if (n <= 1) return 'grid-cols-1 grid-rows-1'
  if (n === 2) return 'grid-cols-1 grid-rows-2 @xl:grid-cols-2 @xl:grid-rows-1'
  if (n === 3 || n === 4) return 'grid-cols-1 @xl:grid-cols-2 @xl:grid-rows-2'
  return 'grid-cols-1 @xl:grid-cols-2 @4xl:grid-cols-3 @4xl:grid-rows-2'
})

function paneSpanClassForIndex(index: number): string | undefined {
  if (pty.zoomedId !== null) return undefined
  if (pty.layoutMode === 'auto' && pty.attachedSessions.length === 3 && index === 2) {
    return '@xl:col-span-2'
  }
  return undefined
}

function paneSpanClass(sessionId: string): string | undefined {
  return paneSpanClassForIndex(reorder.previewSlotFor(sessionId))
}

function paneOrderStyle(sessionId: string): { order: number } | undefined {
  if (!reorder.showGhost.value) return undefined
  const slot = reorder.previewSlotFor(sessionId)
  return slot >= 0 ? { order: slot } : undefined
}
</script>

<template>
  <section
    :aria-label="t('terminal.workspace.aria')"
    class="@container flex min-h-0 min-w-0 flex-1 flex-col bg-paper"
    data-testid="real-terminal-workspace"
  >
    <header v-if="props.inPanel" class="flex h-9 shrink-0 select-none items-center justify-between gap-2 border-b border-line bg-paper px-2.5">
      <div class="flex min-w-0 items-center gap-2">
        <UiTooltip :text="t('terminal.workspace.newTerminal')">
          <button
            type="button"
            data-terminal-launcher
            :aria-label="t('terminal.workspace.newTerminal')"
            :class="`inline-flex h-7 shrink-0 cursor-pointer items-center gap-1 whitespace-nowrap rounded-sm border border-ink bg-ink px-2 text-tiny font-medium text-bg transition-opacity hover:opacity-90 @max-sm:px-1.5 ${INK_FOCUS_CLASSES}`"
            @click="pty.openPalette($event.currentTarget as HTMLElement, { inPanel: true })"
          >
            <UiIcon :icon="Plus" :size="13" />
            <span class="@max-sm:hidden">{{ t('terminal.workspace.newTerminal') }}</span>
          </button>
        </UiTooltip>
        <span class="shrink-0 whitespace-nowrap font-mono text-tiny text-faint">
          {{ t('terminal.workspace.activeCount', { count: pty.activeCount }) }}
        </span>
      </div>

      <div class="flex shrink-0 items-center gap-1">
        <div
          role="group"
          :aria-label="t('terminal.workspace.title')"
          class="inline-flex h-7 shrink-0 items-center gap-0.5 rounded-sm bg-surface-2 p-0.5"
        >
          <UiTooltip v-for="layout in LAYOUT_MODES" :key="layout.mode" :text="t(layout.labelKey)">
            <button
              type="button"
              :aria-label="t(layout.labelKey)"
              :aria-pressed="pty.layoutMode === layout.mode"
              :class="[
                SEGMENT_BUTTON_CLASSES,
                pty.layoutMode === layout.mode ? 'bg-surface text-ink shadow-seg' : 'text-muted hover:text-ink',
              ]"
              @click="pty.setLayoutMode(layout.mode)"
            >
              <UiIcon :icon="layout.icon" :size="13" />
            </button>
          </UiTooltip>
        </div>
        <span class="mx-0.5 h-4 w-px bg-line" aria-hidden="true" />
        <UiTooltip :text="t('terminal.workspace.fullScreen')">
          <button
            type="button"
            data-testid="terminal-panel-full"
            :aria-label="t('terminal.workspace.fullScreen')"
            :class="`grid size-7 shrink-0 cursor-pointer place-items-center rounded-sm text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
            @click="pty.openFullScreen()"
          >
            <UiIcon :icon="Maximize2" :size="13" />
          </button>
        </UiTooltip>
      </div>
    </header>

    <UiNotice v-if="pty.error" class="m-2.5" :text="pty.error" @close="pty.dismissError()" />

    <div
      v-if="pty.restoring && pty.attachedSessions.length === 0"
      class="flex min-h-0 flex-1 items-center justify-center bg-term-bg font-mono text-small text-term-muted"
      data-testid="terminal-workspace-restoring"
    >
      {{ t('terminal.workspace.restoring') }}
    </div>
    <div v-else class="grid min-h-0 flex-1 auto-rows-fr gap-px bg-term-line" :class="gridClasses">
      <PtyTerminalPane
        v-for="session in pty.sessions"
        v-show="
          !pty.isDetached(session.id) &&
            (pty.zoomedId === null || pty.zoomedId === session.id) &&
            !reorder.isHiddenByGhost(session.id)
        "
        :key="session.id"
        :session="session"
        :focused="pty.focusedId === session.id"
        :zoomed="pty.zoomedId === session.id"
        :reorderable="canReorder"
        :dragging="reorder.draggingId.value === session.id"
        :style="paneOrderStyle(session.id)"
        :class="paneSpanClass(session.id)"
        @drag-start="reorder.startDrag($event, session)"
      />
      <TerminalDropGhost
        v-if="reorder.showGhost.value && reorder.draggingSession.value && reorder.overIndex.value !== null"
        :session="reorder.draggingSession.value"
        :style="{ order: reorder.overIndex.value }"
        :class="paneSpanClassForIndex(reorder.overIndex.value)"
      />
    </div>
    <TerminalDragPreview :reorder="reorder" />
  </section>
</template>
