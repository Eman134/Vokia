<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../ui/UiIcon.vue'
import UiNotice from '../../ui/UiNotice.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import PtyTerminalPane from './PtyTerminalPane.vue'
import { usePtyTerminals } from './usePtyTerminals'

const PLUS_ICON = 'M8 3v10M3 8h10'
const FULL_SCREEN_ICON = 'M9.5 2.5h4v4M6.5 13.5h-4v-4M13.5 2.5L9 7M2.5 13.5L7 9'

// No panel o cabeçalho é daqui; em tela cheia as ações ficam na barra superior.
const props = defineProps<{ inPanel: boolean }>()

const { t } = useI18n()
const pty = usePtyTerminals()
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
    :aria-label="t('terminal.workspace.aria')"
    class="@container flex min-h-0 min-w-0 flex-1 flex-col bg-paper"
    data-testid="real-terminal-workspace"
  >
    <header v-if="props.inPanel" class="flex min-h-10 shrink-0 select-none flex-wrap items-center justify-between gap-x-3 gap-y-1.5 border-b border-line bg-paper px-3.5 py-1.5">
      <div class="flex min-w-0 flex-wrap items-center gap-2.5">
        <span class="text-label font-semibold text-ink">{{ t('terminal.workspace.title') }}</span>
        <span class="font-mono text-tiny text-faint">
          {{ t('terminal.workspace.activeCount', { count: pty.activeCount }) }}
        </span>
        <button
          type="button"
          data-terminal-launcher
          :class="`inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-sm border border-ink bg-ink px-2.5 text-small font-medium text-bg transition-opacity hover:opacity-90 ${INK_FOCUS_CLASSES}`"
          @click="pty.openPalette($event.currentTarget as HTMLElement, { inPanel: true })"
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
          data-testid="terminal-panel-full"
          @click="pty.openFullScreen()"
        >
          <UiIcon :path="FULL_SCREEN_ICON" :size="13" />
          <span>{{ t('terminal.workspace.fullScreen') }}</span>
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
