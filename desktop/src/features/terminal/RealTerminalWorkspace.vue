<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../ui/UiIcon.vue'
import UiNotice from '../../ui/UiNotice.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import PtyTerminalPane from './PtyTerminalPane.vue'
import { usePtyTerminals } from './usePtyTerminals'

const PLUS_ICON = 'M8 3v10M3 8h10'
const DOCK_ICON = 'M2 2.5h12v11H2zM2 9h12'
const MINIMIZE_ICON = 'M3.5 8h9'
const DOCK_KEYBOARD_STEP = 0.05

const props = defineProps<{
  hiddenByEditor?: boolean
}>()

const { t } = useI18n()
const pty = usePtyTerminals()
const isVisible = computed(() => pty.workspaceOpen && (pty.dockMode || !props.hiddenByEditor))

function onResizePointerDown(event: PointerEvent): void {
  const handle = event.currentTarget as HTMLElement
  handle.setPointerCapture(event.pointerId)
  const onMove = (move: PointerEvent) => {
    pty.setDockFraction((window.innerHeight - move.clientY) / window.innerHeight)
  }
  const onEnd = () => {
    handle.removeEventListener('pointermove', onMove)
    handle.removeEventListener('pointerup', onEnd)
    handle.removeEventListener('pointercancel', onEnd)
  }
  handle.addEventListener('pointermove', onMove)
  handle.addEventListener('pointerup', onEnd)
  handle.addEventListener('pointercancel', onEnd)
}

function onResizeKeydown(event: KeyboardEvent): void {
  if (event.key === 'ArrowUp') pty.setDockFraction(pty.dockFraction + DOCK_KEYBOARD_STEP)
  else if (event.key === 'ArrowDown') pty.setDockFraction(pty.dockFraction - DOCK_KEYBOARD_STEP)
  else return
  event.preventDefault()
}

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

function paneSpanClass(sessionId: string): string | undefined {
  if (pty.zoomedId !== null) return undefined
  const index = pty.attachedSessions.findIndex((session) => session.id === sessionId)
  if (pty.layoutMode === 'auto' && pty.attachedSessions.length === 3 && index === 2) {
    return '@xl:col-span-2'
  }
  return undefined
}
</script>

<template>
  <section
    v-show="isVisible"
    :aria-label="t('terminal.workspace.aria')"
    class="@container flex flex-col bg-paper"
    :class="
      pty.dockMode
        ? 'fixed right-0 bottom-0 z-45 border-t border-l border-line border-t-graphite-soft shadow-bar'
        : 'min-h-0 min-w-0 flex-1'
    "
    :style="pty.dockMode ? { left: 'var(--rail-w, 88px)', height: pty.dockHeight } : undefined"
    data-testid="real-terminal-workspace"
  >
    <div
      v-if="pty.dockMode"
      role="separator"
      tabindex="0"
      aria-orientation="horizontal"
      :aria-label="t('terminal.workspace.resizeDock')"
      :aria-valuenow="Math.round(pty.dockFraction * 100)"
      :title="t('terminal.workspace.resizeDock')"
      :class="`absolute inset-x-0 -top-1 z-10 h-2 cursor-row-resize touch-none hover:bg-line focus-visible:bg-line ${INK_FOCUS_CLASSES}`"
      data-testid="terminal-dock-resize"
      @pointerdown.prevent="onResizePointerDown"
      @keydown="onResizeKeydown"
    />
    <header v-if="pty.dockMode" class="flex min-h-10 shrink-0 select-none flex-wrap items-center justify-between gap-x-3 gap-y-1.5 border-b border-line bg-paper px-3.5 py-1.5">
      <div class="flex min-w-0 flex-wrap items-center gap-2.5">
        <span class="text-label font-semibold text-ink">{{ t('terminal.workspace.title') }}</span>
        <span class="font-mono text-tiny text-faint">
          {{ t('terminal.workspace.activeCount', { count: pty.activeCount }) }}
        </span>
        <button
          type="button"
          data-terminal-launcher
          :class="`inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-sm border border-ink bg-ink px-2.5 text-small font-medium text-bg transition-opacity hover:opacity-90 ${INK_FOCUS_CLASSES}`"
          @click="pty.openPalette($event.currentTarget as HTMLElement)"
        >
          <UiIcon :path="PLUS_ICON" :size="13" />
          <span>{{ t('terminal.workspace.newTerminal') }}</span>
        </button>
      </div>

      <div class="flex flex-wrap items-center gap-1">
        <button
          type="button"
          :class="[
            'h-7 cursor-pointer rounded-sm px-2.5 text-small font-medium transition-colors',
            INK_FOCUS_CLASSES,
            pty.layoutMode === 'auto' ? 'bg-surface-2 text-ink' : 'text-muted hover:bg-hover hover:text-ink',
          ]"
          @click="pty.setLayoutMode('auto')"
        >
          {{ t('terminal.workspace.layoutAuto') }}
        </button>
        <button
          type="button"
          :class="[
            'h-7 cursor-pointer rounded-sm px-2.5 text-small font-medium transition-colors',
            INK_FOCUS_CLASSES,
            pty.layoutMode === 'columns' ? 'bg-surface-2 text-ink' : 'text-muted hover:bg-hover hover:text-ink',
          ]"
          @click="pty.setLayoutMode('columns')"
        >
          {{ t('terminal.workspace.layoutColumns') }}
        </button>
        <span class="mx-1 h-4 w-px bg-line" aria-hidden="true" />
        <button
          type="button"
          :class="`inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-sm px-2.5 text-small font-medium text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
          @click="pty.toggleDock()"
        >
          <UiIcon :path="DOCK_ICON" :size="13" />
          <span>{{ pty.dockMode ? t('terminal.workspace.fullScreen') : t('terminal.workspace.dock') }}</span>
        </button>
        <button
          type="button"
          :class="`grid size-7 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
          :aria-label="t('terminal.workspace.minimize')"
          :title="t('terminal.workspace.minimize')"
          @click="pty.closeWorkspace()"
        >
          <UiIcon :path="MINIMIZE_ICON" :size="14" />
        </button>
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
        v-show="!pty.isDetached(session.id) && (pty.zoomedId === null || pty.zoomedId === session.id)"
        :key="session.id"
        :session="session"
        :focused="pty.focusedId === session.id"
        :zoomed="pty.zoomedId === session.id"
        :class="paneSpanClass(session.id)"
      />
    </div>
  </section>
</template>
