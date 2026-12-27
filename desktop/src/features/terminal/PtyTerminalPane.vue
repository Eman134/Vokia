<script setup lang="ts">
import { ExternalLink, GripVertical, Maximize2, Minimize2, Pin, RotateCcw, X } from 'lucide-vue-next'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import { Unicode11Addon } from '@xterm/addon-unicode11'
import { WebLinksAddon } from '@xterm/addon-web-links'
import '@xterm/xterm/css/xterm.css'
import UiIcon from '../../ui/UiIcon.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { usePageVisible } from '../../ui/pageVisibility'
import type { PtySessionInfo } from './ptyApi'
import { createInterruptBurstDetector } from './interruptBurst'
import { openPtyOutput, type PtyOutputStream } from './ptyOutput'
import TerminalInterruptOverlay from './TerminalInterruptOverlay.vue'
import { createTerminalRenderer } from './useTerminalRenderer'
import { usePtyTerminals } from './usePtyTerminals'

const HEADER_BUTTON_CLASSES =
  'grid size-5.5 cursor-pointer place-items-center rounded-sm text-term-muted transition-colors duration-150 hover:bg-term-ink/10 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-term-ink motion-reduce:transition-none'
const DRAG_HANDLE_CLASSES =
  '-ml-1 grid size-5 shrink-0 cursor-grab touch-none place-items-center rounded-sm text-term-muted transition-opacity duration-150 hover:bg-term-ink/10 hover:text-term-ink active:cursor-grabbing focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-term-ink motion-reduce:transition-none'
const RESIZE_DEBOUNCE_MS = 45

const props = defineProps<{
  session: PtySessionInfo
  focused: boolean
  zoomed: boolean
  external?: boolean
  reorderable?: boolean
  dragging?: boolean
}>()

const emit = defineEmits<{
  dragStart: [event: PointerEvent]
  // O backend aceita um leitor por janela: quem precisa acompanhar a saída recebe daqui.
  output: [bytes: Uint8Array]
}>()

const { t } = useI18n()
const pty = usePtyTerminals()
const hostRef = ref<HTMLElement | null>(null)

let term: Terminal | null = null
let fitAddon: FitAddon | null = null
let resizeObserver: ResizeObserver | null = null
let output: PtyOutputStream | null = null
let viewObserver: IntersectionObserver | null = null
let resizeTimer: ReturnType<typeof setTimeout> | undefined
let lastCols: number | null = null
let lastRows: number | null = null
let disposed = false
let stopSeenWatch: (() => void) | null = null
const inView = ref(false)
const pageVisible = usePageVisible()
const seen = computed(() => inView.value && pageVisible.value)
const interruptBurst = createInterruptBurstDetector()
const recoveryOpen = ref(false)
const recoveryBusy = ref(false)

const keepAwakeLabel = computed(() => t(props.session.keepAwake ? 'terminal.pane.allowHibernation' : 'terminal.pane.keepAwake'))
const reloadLabel = computed(() => {
  if (props.session.alive) return t('terminal.pane.interruptReload')
  return props.session.resumable ? t('terminal.pane.resume') : t('terminal.pane.restart')
})
const shortDir = computed(() => {
  const raw = props.session.cwd.trim()
  if (!raw) return ''
  const parts = raw.split(/[\\/]/).filter(Boolean)
  return parts.length > 2 ? `~/${parts.slice(-2).join('/')}` : raw
})

function fitAndNotify(): void {
  if (!term || !fitAddon || !hostRef.value) return
  if (hostRef.value.clientWidth < 40 || hostRef.value.clientHeight < 40) return
  try {
    fitAddon.fit()
    if (term.cols !== lastCols || term.rows !== lastRows) {
      lastCols = term.cols
      lastRows = term.rows
      void pty.resize(props.session.id, term.cols, term.rows)
    }
  } catch {
    // Container ainda pode estar fora do layout visível.
  }
}

function scheduleFit(): void {
  clearTimeout(resizeTimer)
  resizeTimer = setTimeout(fitAndNotify, RESIZE_DEBOUNCE_MS)
}

function isPasteShortcut(event: KeyboardEvent): boolean {
  return event.type === 'keydown' && (event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === 'v'
}

function focusTerminal(): void {
  pty.focusPane(props.session.id)
  void pty.wake(props.session)
  if (!recoveryOpen.value) term?.focus()
}

function dismissRecovery(): void {
  recoveryOpen.value = false
  interruptBurst.reset()
  term?.focus()
}

async function reloadFromRecovery(): Promise<void> {
  if (recoveryBusy.value) return
  recoveryBusy.value = true
  try {
    const updated = await pty.resumeSession(props.session.id, { force: true })
    if (updated) dismissRecovery()
  } finally {
    recoveryBusy.value = false
  }
}

async function openShellFromRecovery(): Promise<void> {
  if (recoveryBusy.value) return
  recoveryBusy.value = true
  try {
    const created = await pty.replaceWithSystemShell(props.session, t('terminal.palette.systemShellCmd'))
    if (created) {
      recoveryOpen.value = false
      interruptBurst.reset()
    }
  } finally {
    recoveryBusy.value = false
  }
}

async function closeFromRecovery(): Promise<void> {
  if (recoveryBusy.value) return
  recoveryBusy.value = true
  try {
    recoveryOpen.value = false
    interruptBurst.reset()
    await pty.kill(props.session.id)
  } finally {
    recoveryBusy.value = false
  }
}

onMounted(() => {
  const host = hostRef.value
  if (!host) return

  const isWindows = typeof navigator !== 'undefined' && navigator.userAgent.includes('Windows')

  const rootStyles = getComputedStyle(document.documentElement)
  const cssToken = (name: string, fallback: string) => rootStyles.getPropertyValue(name).trim() || fallback

  const termBg = cssToken('--color-term-bg', '#1f1e1c')
  const termInk = cssToken('--color-term-ink', '#f0ede6')
  const termMuted = cssToken('--color-term-muted', '#a8a298')
  const termDanger = cssToken('--color-term-danger', '#ff7f70')
  const termOk = cssToken('--color-term-ok', '#5fd08e')
  const termWarn = cssToken('--color-term-warn', '#ffa257')
  const termUser = cssToken('--color-term-user', '#7aa2f7')
  const termAccent = cssToken('--color-term-accent', '#a8a5ff')
  const termAgent = cssToken('--color-term-agent', '#7dd3c8')

  term = new Terminal({
    allowProposedApi: true,
    windowsPty: isWindows ? { backend: 'conpty' } : undefined,
    fontFamily: "'Geist Mono Variable', 'Geist Mono', ui-monospace, monospace",
    fontSize: 13,
    lineHeight: 1.4,
    cursorBlink: true,
    scrollback: 5000,
    theme: {
      background: termBg,
      foreground: termInk,
      cursor: termInk,
      scrollbarSliderBackground: termMuted,
      scrollbarSliderHoverBackground: termInk,
      scrollbarSliderActiveBackground: termInk,
      selectionBackground: 'rgba(157, 180, 240, 0.28)',
      black: termBg,
      brightBlack: termMuted,
      red: termDanger,
      brightRed: termDanger,
      green: termOk,
      brightGreen: termOk,
      yellow: termWarn,
      brightYellow: termWarn,
      blue: termUser,
      brightBlue: termUser,
      magenta: termAccent,
      brightMagenta: termAccent,
      cyan: termAgent,
      brightCyan: termAgent,
      white: termInk,
      brightWhite: termInk,
    },
  })

  fitAddon = new FitAddon()
  const unicode11Addon = new Unicode11Addon()
  term.loadAddon(fitAddon)
  term.loadAddon(unicode11Addon)
  term.unicode.activeVersion = '11'
  term.loadAddon(new WebLinksAddon())
  term.open(host)

  // Ajusta cols/rows antes de aplicar o replay para evitar reflow em 80x24.
  fitAndNotify()

  // CLIs como o Claude Code resumem a tarefa atual no título do terminal (OSC 0/2).
  term.onTitleChange((title) => pty.setLiveTitle(props.session.id, title))

  // Sem isso o xterm envia ^V ao processo e o evento nativo de colar nunca chega ao textarea dele.
  term.attachCustomKeyEventHandler((event) => !isPasteShortcut(event))

  term.onData((data) => {
    if (recoveryOpen.value) return
    if (interruptBurst.recordInput(data)) {
      recoveryOpen.value = true
    }
    if (!props.session.alive && !props.session.hibernated) return
    void pty.write(props.session.id, data)
  })

  output = openPtyOutput(
    props.session.id,
    seen.value,
    (bytes, done) => {
      term?.write(bytes, done)
      emit('output', bytes)
    },
    (cause) => pty.reportError(cause),
  )

  const renderer = createTerminalRenderer(term, scheduleFit)
  stopSeenWatch = watch(
    seen,
    (visible) => {
      renderer.setVisible(visible)
      output?.setVisible(visible)
    },
  )
  viewObserver = new IntersectionObserver((entries) => {
    inView.value = entries[entries.length - 1].isIntersecting
  })
  viewObserver.observe(host)

  resizeObserver = new ResizeObserver(scheduleFit)
  resizeObserver.observe(host)

  scheduleFit()
  void document.fonts?.ready.then(() => {
    if (!disposed) scheduleFit()
  })
  if (props.focused) {
    term.focus()
  }
})

watch(
  () => [
    props.focused,
    props.zoomed,
    props.session.alive,
    pty.workspaceOpen,
    pty.dockMode,
    pty.layoutMode,
    pty.totalCount,
  ],
  () => {
    // Fora da vista o hospedeiro mede zero e o ajuste é ignorado.
    scheduleFit()
    if (props.focused && (pty.workspaceOpen || props.external) && !recoveryOpen.value) term?.focus()
  },
)

onUnmounted(() => {
  disposed = true
  clearTimeout(resizeTimer)
  stopSeenWatch?.()
  output?.close()
  viewObserver?.disconnect()
  resizeObserver?.disconnect()
  term?.dispose()
  term = null
  fitAddon = null
  lastCols = null
  lastRows = null
})
</script>

<template>
  <section
    class="group flex min-h-0 min-w-0 flex-col bg-term-bg text-term-ink"
    :class="[
      zoomed ? 'col-span-full row-span-full' : undefined,
      dragging ? 'pointer-events-none select-none opacity-35' : undefined,
    ]"
    :data-pty-pane-id="session.id"
    data-testid="pty-terminal-pane"
    @mousedown="focusTerminal"
  >
    <header
      class="flex h-7.5 shrink-0 select-none items-center justify-between gap-2 border-b border-term-line bg-term-surface px-2.5 font-mono text-tiny text-term-muted"
      :class="focused ? 'shadow-[inset_0_2px_0_var(--color-ink-pen)]' : undefined"
    >
      <div class="flex min-w-0 items-center gap-2">
        <UiTooltip v-if="reorderable && !external && !zoomed" :text="t('terminal.pane.dragToReorder')">
          <button
            type="button"
            data-testid="pty-pane-drag-handle"
            :aria-label="t('terminal.pane.dragToReorder')"
            :class="[
              DRAG_HANDLE_CLASSES,
              dragging ? 'opacity-100 text-term-ink' : 'opacity-0 group-hover:opacity-100 group-focus-within:opacity-100',
            ]"
            @pointerdown.stop="emit('dragStart', $event)"
            @mousedown.stop
          >
            <UiIcon :icon="GripVertical" :size="12" />
          </button>
        </UiTooltip>
        <span
          class="size-1.5 shrink-0 rounded-full"
          :class="session.alive ? 'bg-term-ok' : 'bg-term-muted/45'"
          :title="session.alive ? t('terminal.pane.running') : t('terminal.pane.exited')"
        />
        <span class="min-w-0 truncate font-medium text-term-ink" :title="session.command">
          {{ pty.displayTitle(session) }}
        </span>
        <span v-if="shortDir" class="max-w-[45%] shrink truncate text-term-muted/70" :title="session.cwd">
          {{ shortDir }}
        </span>
        <span v-if="session.hibernated" class="shrink-0 whitespace-nowrap text-term-muted" data-testid="pty-pane-hibernated">
          {{ t('terminal.pane.hibernated') }}
        </span>
        <span v-else-if="!session.alive" class="shrink-0 whitespace-nowrap text-term-warn">
          {{ t('terminal.pane.exitCode', { code: session.exitCode ?? 0 }) }}
        </span>
      </div>

      <div class="flex shrink-0 items-center gap-0.5">
        <UiTooltip v-if="session.canHibernate" :text="keepAwakeLabel">
          <button
            type="button"
            data-testid="pty-pane-keep-awake"
            :class="[HEADER_BUTTON_CLASSES, session.keepAwake ? 'text-term-ok' : 'hover:text-term-ink']"
            :aria-label="keepAwakeLabel"
            :aria-pressed="!!session.keepAwake"
            @click.stop="pty.setKeepAwake(session.id, !session.keepAwake)"
            @mousedown.stop
          >
            <UiIcon :icon="Pin" :size="12" />
          </button>
        </UiTooltip>
        <UiTooltip :text="reloadLabel">
          <button
            type="button"
            data-testid="pty-pane-resume"
            :disabled="recoveryBusy"
            :class="`${HEADER_BUTTON_CLASSES} hover:text-term-ok disabled:cursor-not-allowed disabled:opacity-40`"
            :aria-label="reloadLabel"
            @click.stop="reloadFromRecovery"
            @mousedown.stop
          >
            <UiIcon :icon="RotateCcw" :size="12" />
          </button>
        </UiTooltip>
        <template v-if="!external">
          <UiTooltip :text="t('terminal.pane.openExternal')">
            <button
              type="button"
              :class="`${HEADER_BUTTON_CLASSES} hover:text-term-ink`"
              :aria-label="t('terminal.pane.openExternal')"
              @click.stop="pty.detach(session)"
            >
              <UiIcon :icon="ExternalLink" :size="12" />
            </button>
          </UiTooltip>
          <UiTooltip :text="zoomed ? t('terminal.pane.restore') : t('terminal.pane.maximize')">
            <button
              type="button"
              :class="`${HEADER_BUTTON_CLASSES} hover:text-term-ink`"
              :aria-label="zoomed ? t('terminal.pane.restore') : t('terminal.pane.maximize')"
              @click.stop="pty.toggleZoom(session.id)"
            >
              <UiIcon :icon="zoomed ? Minimize2 : Maximize2" :size="12" />
            </button>
          </UiTooltip>
        </template>
        <UiTooltip :text="t('terminal.pane.close')">
          <button
            type="button"
            :class="`${HEADER_BUTTON_CLASSES} hover:text-term-danger`"
            :aria-label="t('terminal.pane.close')"
            @click.stop="pty.kill(session.id)"
          >
            <UiIcon :icon="X" :size="13" />
          </button>
        </UiTooltip>
      </div>
    </header>

    <div class="relative min-h-0 flex-1 overflow-hidden">
      <div ref="hostRef" class="h-full w-full overflow-hidden p-1.5" />
      <TerminalInterruptOverlay
        v-if="recoveryOpen"
        :busy="recoveryBusy"
        @reload="reloadFromRecovery"
        @open-shell="openShellFromRecovery"
        @close="closeFromRecovery"
        @dismiss="dismissRecovery"
      />
    </div>
  </section>
</template>
