<script lang="ts">
export type StepGlyphKind = 'done' | 'running' | 'pending' | 'blocked'
</script>

<script setup lang="ts">
defineProps<{ kind: StepGlyphKind }>()

// Formas distintas além da cor: pronto = círculo cheio com ✓; em andamento = anel com centro ativo; pendente = tracejado; bloqueado = anel com !.
const TONE_CLASSES: Record<StepGlyphKind, string> = {
  done: 'text-ok',
  running: 'text-accent',
  pending: 'text-faint',
  blocked: 'text-warn-text',
}
</script>

<template>
  <svg class="size-3.5 shrink-0" :class="TONE_CLASSES[kind]" viewBox="0 0 16 16" fill="none" stroke-linecap="round" aria-hidden="true">
    <template v-if="kind === 'done'">
      <circle cx="8" cy="8" r="6.5" fill="currentColor" />
      <path d="M5.2 8.2 7.1 10.1 11 6" stroke="var(--color-accent-ink)" stroke-width="1.6" stroke-linejoin="round" />
    </template>
    <template v-else-if="kind === 'running'">
      <circle cx="8" cy="8" r="6" stroke="currentColor" stroke-width="1.5" />
      <circle cx="8" cy="8" r="2.7" fill="currentColor" class="animate-pulse motion-reduce:animate-none" />
    </template>
    <template v-else-if="kind === 'blocked'">
      <circle cx="8" cy="8" r="6" stroke="currentColor" stroke-width="1.5" />
      <path d="M8 5v3.4M8 11v.1" stroke="currentColor" stroke-width="1.6" />
    </template>
    <circle v-else cx="8" cy="8" r="5.5" stroke="currentColor" stroke-width="1.4" stroke-dasharray="2.4 2" stroke-linecap="butt" />
  </svg>
</template>
