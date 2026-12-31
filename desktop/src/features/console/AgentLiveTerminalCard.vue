<script setup lang="ts">
import { computed, nextTick, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiStateGlyph from '../../ui/UiStateGlyph.vue'
import type { StateGlyphId, StateGlyphTone } from '../../ui/stateGlyphs'
import { startVisibleInterval } from '../../ui/pageVisibility'
import type { ToolActivity } from '../team/events'

const props = defineProps<{ tools: readonly ToolActivity[] }>()

const COPY_FEEDBACK_MS = 1600
const SHOW_AFTER_MS = 60_000
const TICK_MS = 1000
const ACTION_BUTTON_CLASSES =
  'shrink-0 cursor-pointer rounded-sm border border-line bg-surface px-1.5 py-0.5 text-tiny font-medium text-muted transition-colors hover:text-ink disabled:cursor-not-allowed disabled:opacity-40'

const { t } = useI18n()
const expanded = ref(false)
const copied = ref(false)
const outputEl = ref<HTMLElement | null>(null)
const stickToBottom = ref(true)
const now = ref(Date.now())
const startedAtByCallId = new Map<string, number>()
let copyTimer: number | undefined
let stopTicking: (() => void) | null = null

const activeCommand = computed<ToolActivity | undefined>(() => {
  const commands = props.tools.filter((tool) => tool.category === 'command')
  if (commands.length === 0) return undefined
  for (let i = commands.length - 1; i >= 0; i -= 1) {
    if (commands[i]?.status === 'running') return commands[i]
  }
  for (let i = commands.length - 1; i >= 0; i -= 1) {
    if (commands[i]?.result && commands[i]!.result!.trim() !== '') return commands[i]
  }
  return undefined
})

const commandLabel = computed(() => activeCommand.value?.target?.trim() || activeCommand.value?.name || '')
const outputText = computed(() => activeCommand.value?.result?.trimEnd() ?? '')
const isRunning = computed(() => activeCommand.value?.status === 'running')
const isFailed = computed(() => activeCommand.value?.status === 'failed')
const exitCode = computed(() => activeCommand.value?.exitCode)
const statusGlyph = computed<{ state: StateGlyphId; tone: StateGlyphTone; still: boolean }>(() => {
  if (isRunning.value) return { state: 'cmd', tone: 'accent', still: false }
  if (isFailed.value) return { state: 'err', tone: 'danger', still: true }
  return { state: 'done', tone: 'ok', still: true }
})

const shouldShow = computed(() => {
  const cmd = activeCommand.value
  if (!cmd) return false
  if (cmd.status === 'running') {
    const startedAt = startedAtByCallId.get(cmd.callId)
    return startedAt !== undefined && now.value - startedAt > SHOW_AFTER_MS
  }
  return cmd.durationMs !== undefined && cmd.durationMs > SHOW_AFTER_MS
})

function syncTimer(running: boolean): void {
  if (running) {
    stopTicking ??= startVisibleInterval(() => (now.value = Date.now()), TICK_MS)
  } else {
    stopTicking?.()
    stopTicking = null
  }
}

watch(
  activeCommand,
  (cmd, prev) => {
    if (cmd && cmd.status === 'running' && !startedAtByCallId.has(cmd.callId)) {
      startedAtByCallId.set(cmd.callId, Date.now())
      now.value = Date.now()
    }
    if (cmd?.callId !== prev?.callId) {
      expanded.value = false
    }
    syncTimer(cmd?.status === 'running')
  },
  { immediate: true },
)

function onScroll(): void {
  const el = outputEl.value
  if (!el) return
  const distanceFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight
  stickToBottom.value = distanceFromBottom <= 16
}

async function copyOutput(): Promise<void> {
  if (!outputText.value) return
  try {
    await navigator.clipboard.writeText(outputText.value)
    copied.value = true
    window.clearTimeout(copyTimer)
    copyTimer = window.setTimeout(() => {
      copied.value = false
    }, COPY_FEEDBACK_MS)
  } catch {
    copied.value = false
  }
}

watch(
  outputText,
  async () => {
    if (!stickToBottom.value) return
    await nextTick()
    if (outputEl.value) {
      outputEl.value.scrollTop = outputEl.value.scrollHeight
    }
  },
  { flush: 'post' },
)

onUnmounted(() => {
  window.clearTimeout(copyTimer)
  stopTicking?.()
})
</script>

<template>
  <div
    v-if="shouldShow"
    class="mt-0.5 flex min-w-0 flex-col gap-1.5 rounded-md border border-line bg-surface-2/60 px-2.5 py-2"
    role="region"
    :aria-label="t('team.liveTerminal.aria')"
    data-testid="message-live-terminal"
  >
    <div class="flex min-w-0 items-center gap-1.5 text-tiny">
      <UiStateGlyph
        :state="statusGlyph.state"
        :tone="statusGlyph.tone"
        :still="statusGlyph.still"
        :size="13"
      />
      <span class="shrink-0 select-none font-mono text-muted" aria-hidden="true">$</span>
      <span class="min-w-0 flex-1 truncate font-mono font-medium text-ink" :title="commandLabel">
        {{ commandLabel }}
      </span>
      <span
        v-if="!isRunning && exitCode !== undefined"
        class="shrink-0 rounded-sm bg-surface px-1.5 py-0.5 font-mono text-tiny"
        :class="exitCode === 0 ? 'text-muted' : 'text-danger'"
      >
        {{ t('team.liveTerminal.exitCode', { code: exitCode }) }}
      </span>
      <button
        type="button"
        :class="ACTION_BUTTON_CLASSES"
        :disabled="!outputText"
        @click.stop="void copyOutput()"
      >
        {{ copied ? t('team.liveTerminal.copied') : t('team.liveTerminal.copy') }}
      </button>
      <button
        v-if="outputText || isRunning"
        type="button"
        :class="ACTION_BUTTON_CLASSES"
        @click.stop="expanded = !expanded"
      >
        {{ expanded ? t('team.liveTerminal.collapse') : t('team.liveTerminal.expand') }}
      </button>
    </div>
    <template v-if="expanded">
      <pre
        v-if="outputText"
        ref="outputEl"
        class="max-h-80 min-w-0 overflow-y-auto rounded-sm bg-surface/70 px-2 py-1.5 font-mono text-tiny leading-relaxed whitespace-pre-wrap break-words text-ink"
        data-testid="message-live-terminal-output"
        @scroll="onScroll"
      >{{ outputText }}</pre>
      <p v-else class="font-mono text-tiny italic text-muted">
        {{ t('team.liveTerminal.waiting') }}
      </p>
    </template>
  </div>
</template>
