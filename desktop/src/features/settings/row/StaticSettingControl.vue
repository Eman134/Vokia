<script setup lang="ts">
import type { SettingsControl } from '../configuracoesSample'

export type StaticControl = Extract<SettingsControl, { kind: 'code' | 'keys' }>

const CODE_CLASSES: Record<'plain' | 'ok' | 'danger', string> = {
  plain: 'font-mono text-caption text-muted',
  ok: 'rounded-sm bg-ok-soft px-2 py-0.5 font-mono text-small text-ok',
  danger: 'rounded-sm bg-danger/10 px-2 py-0.5 font-mono text-small text-danger',
}
const KEY_CLASSES = 'rounded-sm border border-line bg-surface-2 px-1.5 font-mono text-small text-ink'

defineProps<{ control: StaticControl }>()
</script>

<template>
  <template v-if="control.kind === 'code'">
    <span v-for="value in control.values" :key="value" :class="CODE_CLASSES[control.tone ?? 'plain']">{{ value }}</span>
  </template>
  <template v-else>
    <kbd v-for="key in control.keys" :key="key" :class="KEY_CLASSES">{{ key }}</kbd>
  </template>
</template>
