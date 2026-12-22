<script setup lang="ts">
import { useI18n } from 'vue-i18n'

defineProps<{
  title: string
  symbol: string
  count: number
  action: string
}>()

const KEY_CLASSES = 'rounded-sm border border-line bg-surface px-1 font-mono leading-4 text-muted'

const { t } = useI18n()
</script>

<template>
  <div class="absolute bottom-full z-40 mb-2 flex max-w-[calc(100vw-2rem)] flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper">
    <div class="flex items-center justify-between border-b border-line bg-paper/80 px-2.5 py-1.5">
      <span class="flex items-center gap-1.5 text-[11px] font-semibold tracking-tight text-ink">
        <span class="grid size-4 place-items-center rounded-sm border border-line bg-surface font-mono text-[10px] font-bold text-ink">{{ symbol }}</span>
        <span>{{ title }}</span>
      </span>
      <span class="font-mono text-[10px] text-faint tabular-nums">{{ count }}</span>
    </div>

    <slot />

    <div class="flex items-center justify-between border-t border-line bg-paper/70 px-2.5 py-1 text-[10px] text-faint">
      <span class="flex items-center gap-2">
        <span class="inline-flex items-center gap-1"><kbd :class="KEY_CLASSES">↑↓</kbd> {{ t('team.menus.hintNavigate') }}</span>
        <span class="inline-flex items-center gap-1"><kbd :class="KEY_CLASSES">↵</kbd> {{ action }}</span>
      </span>
      <span class="inline-flex items-center gap-1"><kbd :class="KEY_CLASSES">esc</kbd> {{ t('team.menus.hintClose') }}</span>
    </div>
  </div>
</template>
