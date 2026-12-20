<script setup lang="ts">
import { nextTick, ref } from 'vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

export interface PlanTab {
  id: string
  label: string
  mark?: string
}

const props = defineProps<{ tabs: readonly PlanTab[]; ariaLabel: string; addLabel?: string }>()
const active = defineModel<string>('active', { required: true })
defineEmits<{ add: [] }>()

const list = ref<HTMLElement>()

async function move(offset: number): Promise<void> {
  const index = props.tabs.findIndex((tab) => tab.id === active.value)
  const next = props.tabs[(index + offset + props.tabs.length) % props.tabs.length]
  if (!next) return
  active.value = next.id
  await nextTick()
  list.value?.querySelector<HTMLElement>(`[data-tab-id="${next.id}"]`)?.focus()
}
</script>

<template>
  <div
    ref="list"
    class="flex items-center gap-1 overflow-x-auto border-b border-line"
    role="tablist"
    :aria-label="ariaLabel"
    data-testid="plan-tabs"
    @keydown.right.prevent="move(1)"
    @keydown.left.prevent="move(-1)"
  >
    <button
      v-for="tab in tabs"
      :key="tab.id"
      type="button"
      role="tab"
      :aria-selected="active === tab.id"
      :tabindex="active === tab.id ? 0 : -1"
      :data-tab-id="tab.id"
      :class="[
        'inline-flex h-9 shrink-0 cursor-pointer items-center gap-1.5 border-b-2 px-3 text-small transition-colors',
        INK_FOCUS_CLASSES,
        active === tab.id ? 'border-accent font-semibold text-ink' : 'border-transparent text-muted hover:bg-hover hover:text-ink',
      ]"
      @click="active = tab.id"
    >
      <span v-if="tab.mark" aria-hidden="true" class="font-mono text-meta text-faint">{{ tab.mark }}</span>
      <span class="max-w-44 truncate">{{ tab.label }}</span>
    </button>
    <button
      v-if="addLabel"
      type="button"
      data-testid="plan-tab-add"
      :class="`ml-1 inline-flex h-7 shrink-0 cursor-pointer items-center gap-1 rounded-sm border border-dashed border-line px-2 text-meta text-muted transition-colors hover:border-graphite hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
      @click="$emit('add')"
    >
      + {{ addLabel }}
    </button>
  </div>
</template>
