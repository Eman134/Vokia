<script setup lang="ts">
import { computed, ref } from 'vue'
import { EFFORT_LABELS } from '../providerModelCatalog'
import type { ReasoningEffort } from '../../team/teamApi'

const props = withDefaults(
  defineProps<{
    levels: readonly ReasoningEffort[]
    modelValue: ReasoningEffort
    disabled?: boolean
    compact?: boolean
    inline?: boolean
  }>(),
  {
    disabled: false,
    compact: false,
    inline: false,
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: ReasoningEffort]
  change: [value: ReasoningEffort]
}>()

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

const hintText = computed(() => {
  if (props.modelValue === 'low') return 'Respostas mais rápidas e econômicas'
  if (props.modelValue === 'medium') return 'Equilíbrio entre velocidade e qualidade'
  if (isHighCost.value) return 'Consome limites de uso mais rápido'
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
  }
}
</script>

<template>
  <!-- Modo inline: compacto, elegante e arrastável bem ao lado do modelo -->
  <div
    v-if="inline"
    class="inline-flex shrink-0 items-center gap-2 select-none"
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
      :aria-valuetext="EFFORT_LABELS[modelValue]"
      :aria-disabled="disabled"
      class="relative flex h-5 w-24 cursor-pointer items-center rounded-full bg-surface-2 p-0.5 shadow-inner transition-all duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-feature-purple"
      :class="disabled ? 'cursor-not-allowed opacity-50' : ''"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="onPointerUp"
      @pointercancel="onPointerUp"
      @keydown="onKeydown"
    >
      <div
        class="pointer-events-none relative h-full overflow-hidden rounded-full transition-[width] duration-150 ease-out"
        :style="{
          width: `max(16px, ${percent}%)`,
          background: 'linear-gradient(90deg, #2563eb 0%, #6366f1 48%, #a855f7 100%)',
        }"
      >
        <span class="absolute top-1 left-1/4 size-0.5 rounded-full bg-white/80" />
        <span class="absolute bottom-1 left-[55%] size-0.5 rounded-full bg-white/65" />
        <span class="absolute top-1.5 left-[78%] size-0.5 rounded-full bg-white/85" />
      </div>

      <span
        class="pointer-events-none absolute top-1/2 size-4 -translate-y-1/2 rounded-full bg-white shadow-sm ring-1 ring-black/15 transition-[left,transform] duration-150 ease-out"
        :class="dragging ? 'scale-115 shadow-md' : 'hover:scale-105'"
        :style="{ left: `calc(${ratio} * (100% - 18px) + 1px)` }"
      />
    </div>

    <span
      class="w-14 text-right text-[10px] font-semibold transition-colors duration-150"
      :class="isHighCost ? 'text-feature-purple' : 'text-muted'"
    >
      {{ EFFORT_LABELS[modelValue] }}
    </span>
  </div>

  <!-- Modo padrão / painel -->
  <div v-else class="flex flex-col gap-2 select-none" :class="compact ? 'w-full' : 'min-w-44'">
    <div v-if="hintText" class="text-center text-[11px] font-medium transition-colors" :class="isHighCost ? 'text-feature-purple' : 'text-muted'">
      {{ hintText }}
    </div>

    <div
      ref="trackRef"
      role="slider"
      tabindex="0"
      :aria-valuemin="0"
      :aria-valuemax="Math.max(0, levels.length - 1)"
      :aria-valuenow="currentIndex"
      :aria-valuetext="EFFORT_LABELS[modelValue]"
      :aria-disabled="disabled"
      class="relative flex h-7 cursor-pointer items-center rounded-full bg-surface-2 p-0.5 transition-opacity focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-feature-purple"
      :class="disabled ? 'cursor-not-allowed opacity-50' : ''"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="onPointerUp"
      @pointercancel="onPointerUp"
      @keydown="onKeydown"
    >
      <div
        class="pointer-events-none relative h-full overflow-hidden rounded-full transition-[width] duration-150 ease-out"
        :style="{
          width: `max(24px, ${percent}%)`,
          background: 'linear-gradient(90deg, #2563eb 0%, #6366f1 48%, #a855f7 100%)',
        }"
      >
        <span class="absolute top-1.5 left-1/4 size-0.5 rounded-full bg-white/75" />
        <span class="absolute bottom-2 left-[42%] size-0.5 rounded-full bg-white/60" />
        <span class="absolute top-2 left-[60%] size-1 rounded-full bg-white/70" />
        <span class="absolute bottom-1.5 left-[74%] size-0.5 rounded-full bg-white/80" />
      </div>

      <span
        class="pointer-events-none absolute top-1/2 size-6 -translate-y-1/2 rounded-full bg-white shadow-md ring-1 ring-black/10 transition-[left,transform] duration-150 ease-out"
        :class="dragging ? 'scale-110' : ''"
        :style="{ left: `calc(${ratio} * (100% - 26px) + 1px)` }"
      />
    </div>

    <div class="flex items-center justify-between gap-1 px-0.5">
      <button
        v-for="(level, idx) in levels"
        :key="level"
        type="button"
        :disabled="disabled"
        class="cursor-pointer text-[10px] transition-colors disabled:cursor-not-allowed"
        :class="idx === currentIndex ? 'font-semibold text-ink' : 'text-faint hover:text-muted'"
        @click="selectIndex(idx)"
      >
        {{ EFFORT_LABELS[level] }}
      </button>
    </div>
  </div>
</template>
