<script setup lang="ts">
import { computed } from 'vue'
import type { PtySessionInfo } from './ptyApi'
import { usePtyTerminals } from './usePtyTerminals'

const props = defineProps<{
  session: PtySessionInfo
}>()

const pty = usePtyTerminals()

const shortDir = computed(() => {
  const raw = props.session.cwd.trim()
  if (!raw) return ''
  const parts = raw.split(/[\\/]/).filter(Boolean)
  return parts.length > 2 ? `~/${parts.slice(-2).join('/')}` : raw
})
</script>

<template>
  <div
    class="flex min-h-0 min-w-0 select-none bg-term-bg p-1.5"
    aria-hidden="true"
    data-testid="terminal-drop-ghost"
  >
    <div
      class="flex min-h-0 min-w-0 flex-1 flex-col items-center justify-center gap-1.5 rounded-sm border-2 border-dashed border-accent/60 bg-accent-soft/20 px-4 py-3 text-center font-mono text-tiny text-term-ink/85"
    >
      <div class="flex max-w-full items-center gap-2">
        <span
          class="size-1.5 shrink-0 rounded-full"
          :class="session.alive ? 'bg-term-ok' : 'bg-term-muted/45'"
        />
        <span class="truncate font-medium">{{ pty.displayTitle(session) }}</span>
      </div>
      <span v-if="shortDir" class="max-w-full truncate text-term-muted/75">
        {{ shortDir }}
      </span>
    </div>
  </div>
</template>
