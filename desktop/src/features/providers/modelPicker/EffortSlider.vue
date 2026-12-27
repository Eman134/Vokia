<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { EFFORT_LABELS } from '../providerModelCatalog'
import type { ReasoningEffort } from '../../team/teamApi'

const props = withDefaults(
  defineProps<{
    levels: readonly ReasoningEffort[]
    modelValue: ReasoningEffort
    disabled?: boolean
    compact?: boolean
    inline?: boolean
    highlighted?: boolean
    label?: string
  }>(),
  {
    disabled: false,
    compact: false,
    inline: false,
    highlighted: false,
    label: undefined,
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: ReasoningEffort]
  change: [value: ReasoningEffort]
  confirm: []
}>()

const { t } = useI18n()
const trackRef = ref<HTMLElement | null>(null)
const dragging = ref(false)

const currentIndex = computed(() => {
  const idx = props.levels.indexOf(props.modelValue)
  return idx >= 0 ? idx : Math.min(1, Math.max(0, props.levels.length - 1))
})

const ratio = computed(() => {
  if (props.levels.length <= 1) return 1
  return currentIndex.value / (props.levels.length - 1)
})

const percent = computed(() => Math.round(ratio.value * 100))

const isHighCost = computed(
  () => props.modelValue === 'high' || props.modelValue === 'xhigh' || props.modelValue === 'max',
)

const shortLabel = computed(() => {
  const raw = EFFORT_LABELS[props.modelValue] ?? props.modelValue
  return raw === 'Maximum' ? 'Max' : raw
})

const hintText = computed(() => {
  if (props.modelValue === 'low') return t('providers.effortHint.low')
  if (props.modelValue === 'medium') return t('providers.effortHint.medium')
  if (isHighCost.value) return t('providers.effortHint.high')
  return ''
})

function selectIndex(index: number): void {
  if (props.disabled || props.levels.length === 0) return
  const clamped = Math.max(0, Math.min(props.levels.length - 1, index))
  const next = props.levels[clamped]
  if (next !== props.modelValue) {
    emit('update:modelValue', next)
    emit('change', next)
  }
}

function indexFromClientX(clientX: number): number {
  const el = trackRef.value
  if (!el || props.levels.length <= 1) return 0
  const rect = el.getBoundingClientRect()
  if (rect.width <= 0) return 0
  const raw = (clientX - rect.left) / rect.width
  const clamped = Math.max(0, Math.min(1, raw))
  return Math.round(clamped * (props.levels.length - 1))
}

function onPointerDown(event: PointerEvent): void {
  if (props.disabled || props.levels.length <= 1) return
  event.stopPropagation()
  dragging.value = true
  trackRef.value?.setPointerCapture(event.pointerId)
  selectIndex(indexFromClientX(event.clientX))
}

function onPointerMove(event: PointerEvent): void {
  if (!dragging.value) return
  event.stopPropagation()
  selectIndex(indexFromClientX(event.clientX))
}

function onPointerUp(event: PointerEvent): void {
  if (!dragging.value) return
  event.stopPropagation()
  dragging.value = false
  if (trackRef.value?.hasPointerCapture(event.pointerId)) {
    trackRef.value.releasePointerCapture(event.pointerId)
  }
}

function onKeydown(event: KeyboardEvent): void {
  if (props.disabled) return
  if (event.key === 'ArrowRight' || event.key === 'ArrowUp') {
    event.preventDefault()
    event.stopPropagation()
    selectIndex(currentIndex.value + 1)
  } else if (event.key === 'ArrowLeft' || event.key === 'ArrowDown') {
    event.preventDefault()
    event.stopPropagation()
    selectIndex(currentIndex.value - 1)
  } else if (event.key === 'Home') {
    event.preventDefault()
    event.stopPropagation()
    selectIndex(0)
  } else if (event.key === 'End') {
    event.preventDefault()
    event.stopPropagation()
    selectIndex(props.levels.length - 1)
  } else if (event.key === 'Enter') {
    event.preventDefault()
    event.stopPropagation()
    emit('confirm')
  }
}
</script>

<template>
  <!-- Modo inline: nativo do design Vokia (papel, borda sutil e laranja accent) -->
  <div
    v-if="inline"
    class="inline-flex shrink-0 items-center gap-2 rounded-full border px-1.5 py-0.5 select-none transition-[border-color,box-shadow,background-color] duration-200 focus-within:border-ink-pen focus-within:ring-2 focus-within:ring-ink-pen/25"
    :class="
      highlighted
        ? 'border-ink-pen bg-surface ring-2 ring-ink-pen/30 shadow-seg'
        : 'border-line/80 bg-paper'
    "
    :data-highlighted="highlighted ? 'true' : undefined"
    :title="hintText"
    @click.stop
  >
    <div
      ref="trackRef"
      role="slider"
      tabindex="0"
      :aria-valuemin="0"
      :aria-valuemax="Math.max(0, levels.length - 1)"
      :aria-valuenow="currentIndex"
      :aria-label="label"
      :aria-valuetext="EFFORT_LABELS[modelValue]"
      :aria-disabled="disabled"
      class="relative flex h-4 w-20 cursor-pointer items-center rounded-full border border-line bg-surface-2 p-px transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
      :class="disabled ? 'cursor-not-allowed opacity-50' : ''"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="onPointerUp"
      @pointercancel="onPointerUp"
      @keydown="onKeydown"
    >
      <!-- Discrete snap ticks -->
      <div class="pointer-events-none absolute inset-x-1.5 top-1/2 flex -translate-y-1/2 items-center justify-between">
        <span
          v-for="(level, idx) in levels"
          :key="level"
          class="size-1 rounded-full transition-colors duration-150"
          :class="idx <= currentIndex ? 'bg-accent-ink/45' : 'bg-faint/35'"
        />
      </div>

      <!-- Warm Vokia orange fill -->
      <div
        class="pointer-events-none relative h-full rounded-full transition-[width] duration-150 ease-out"
        :style="{
          width: `max(12px, ${percent}%)`,
          background: 'linear-gradient(90deg, color-mix(in srgb, var(--color-accent) 72%, var(--color-warn)) 0%, var(--color-accent) 100%)',
        }"
      />

      <!-- Clean paper thumb without harsh outline -->
      <span
        class="pointer-events-none absolute top-1/2 size-3.5 -translate-y-1/2 rounded-full border border-ink/20 bg-surface shadow-seg transition-[left,transform,border-color] duration-150 ease-out"
        :class="dragging ? 'scale-115 border-accent/60 shadow' : 'hover:scale-105'"
        :style="{ left: `calc(${ratio} * (100% - 14px))` }"
      />
    </div>

    <span
      class="min-w-11 pr-0.5 text-right font-mono text-micro font-semibold tracking-tight transition-colors duration-150"
      :class="isHighCost ? 'text-accent' : 'text-ink/80'"
    >
      {{ shortLabel }}
    </span>
  </div>

  <!-- Modo painel / expandido -->
  <div v-else class="flex flex-col gap-2 select-none" :class="compact ? 'w-full' : 'min-w-44'">
    <div
      v-if="hintText"
      class="text-center text-tiny font-medium transition-colors"
      :class="isHighCost ? 'text-accent' : 'text-muted'"
    >
      {{ hintText }}
    </div>

    <div
      ref="trackRef"
      role="slider"
      tabindex="0"
      :aria-valuemin="0"
      :aria-valuemax="Math.max(0, levels.length - 1)"
      :aria-valuenow="currentIndex"
      :aria-label="label"
      :aria-valuetext="EFFORT_LABELS[modelValue]"
      :aria-disabled="disabled"
      class="relative flex h-6 cursor-pointer items-center rounded-full border border-line bg-surface-2 p-0.5 transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
      :class="disabled ? 'cursor-not-allowed opacity-50' : ''"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="onPointerUp"
      @pointercancel="onPointerUp"
      @keydown="onKeydown"
    >
      <div class="pointer-events-none absolute inset-x-2.5 top-1/2 flex -translate-y-1/2 items-center justify-between">
        <span
          v-for="(level, idx) in levels"
          :key="level"
          class="size-1 rounded-full transition-colors duration-150"
          :class="idx <= currentIndex ? 'bg-accent-ink/50' : 'bg-faint/40'"
        />
      </div>

      <div
        class="pointer-events-none relative h-full rounded-full transition-[width] duration-150 ease-out"
        :style="{
          width: `max(20px, ${percent}%)`,
          background: 'linear-gradient(90deg, color-mix(in srgb, var(--color-accent) 72%, var(--color-warn)) 0%, var(--color-accent) 100%)',
        }"
      />

      <span
        class="pointer-events-none absolute top-1/2 size-5 -translate-y-1/2 rounded-full border border-ink/20 bg-surface shadow-seg transition-[left,transform,border-color] duration-150 ease-out"
        :class="dragging ? 'scale-110 border-accent/60 shadow' : ''"
        :style="{ left: `calc(${ratio} * (100% - 20px))` }"
      />
    </div>

    <div class="flex items-center justify-between gap-1 px-0.5">
      <button
        v-for="(level, idx) in levels"
        :key="level"
        type="button"
        :disabled="disabled"
        class="cursor-pointer text-micro transition-colors disabled:cursor-not-allowed"
        :class="idx === currentIndex ? 'font-semibold text-accent' : 'text-faint hover:text-muted'"
        @click="selectIndex(idx)"
      >
        {{ EFFORT_LABELS[level] === 'Maximum' ? 'Max' : EFFORT_LABELS[level] }}
      </button>
    </div>
  </div>
</template>
