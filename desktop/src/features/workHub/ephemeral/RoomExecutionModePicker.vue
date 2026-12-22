<script setup lang="ts">
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import BypassWarning from '../../permissions/BypassWarning.vue'
import {
  DEFAULT_EXECUTION_MODE,
  EXECUTION_MODES,
  EXECUTION_MODE_INFO,
  type ExecutionMode,
} from '../../permissions/executionModes'
import { useExecutionMode } from '../../permissions/useExecutionMode'
import { INK_FOCUS_CLASSES, SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'

const props = withDefaults(
  defineProps<{
    projectId: number | null
    modelValue: ExecutionMode
    placement?: 'up' | 'down'
  }>(),
  {
    placement: 'up',
  },
)

const emit = defineEmits<{
  'update:modelValue': [mode: ExecutionMode]
}>()

const { t } = useI18n()
const store = useExecutionMode()
const open = ref(false)
const warningOpen = ref(false)
const rootRef = ref<HTMLElement | null>(null)

watch(
  () => props.projectId,
  (id) => {
    if (id !== null) {
      void store.load(id).then(() => {
        emit('update:modelValue', store.modeOf(id))
      })
    }
  },
  { immediate: true },
)

const activeMode = computed<ExecutionMode>(() =>
  props.projectId !== null ? store.modeOf(props.projectId) : props.modelValue || DEFAULT_EXECUTION_MODE,
)
const current = computed(() => EXECUTION_MODE_INFO[activeMode.value])

function applyMode(next: ExecutionMode): void {
  emit('update:modelValue', next)
  if (props.projectId !== null) {
    void store.set(props.projectId, next)
  }
}

function select(next: ExecutionMode): void {
  open.value = false
  if (next === activeMode.value) return
  if (next === 'bypass' && !store.warningAcknowledged) {
    warningOpen.value = true
    return
  }
  applyMode(next)
}

function acceptWarning(): void {
  store.acknowledgeWarning()
  applyMode('bypass')
}

function onPointerDown(event: PointerEvent): void {
  if (open.value && event.target instanceof Node && !rootRef.value?.contains(event.target)) {
    open.value = false
  }
}

function onKeydown(event: KeyboardEvent): void {
  if (open.value && event.key === 'Escape') {
    open.value = false
  }
}

onMounted(() => {
  window.addEventListener('pointerdown', onPointerDown)
  window.addEventListener('keydown', onKeydown)
})

onUnmounted(() => {
  window.removeEventListener('pointerdown', onPointerDown)
  window.removeEventListener('keydown', onKeydown)
})
</script>

<template>
  <div ref="rootRef" class="relative inline-flex items-center">
    <button
      type="button"
      class="inline-flex cursor-pointer items-center gap-1 rounded-sm px-1.5 py-0.5 text-tiny transition-colors hover:bg-hover"
      :class="[current.colorClass, INK_FOCUS_CLASSES]"
      :title="t('team.executionMode.buttonLabel', { label: current.label })"
      aria-haspopup="listbox"
      :aria-expanded="open"
      @click="open = !open"
    >
      <svg
        class="size-3.5 shrink-0"
        viewBox="0 0 16 16"
        fill="none"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <path :d="current.icon" />
      </svg>
      <span class="whitespace-nowrap">{{ current.label }}</span>
    </button>

    <div
      v-if="open"
      :class="[
        'absolute right-0 z-30 w-72 rounded-md border border-line bg-surface p-1.5 shadow-paper',
        placement === 'down' ? 'top-full mt-1.5' : 'bottom-full mb-1.5',
      ]"
    >
      <ul role="listbox" :aria-label="t('settings.executionModeLabel')" class="flex flex-col gap-0.5">
        <li v-for="option in EXECUTION_MODES" :key="option" role="presentation">
          <button
            type="button"
            role="option"
            :aria-selected="option === activeMode"
            :class="[
              'flex w-full cursor-pointer items-start gap-2.5 rounded-md px-2.5 py-2 text-left transition-colors',
              option === activeMode ? SELECTED_ROW_CLASSES : 'hover:bg-surface-2',
              INK_FOCUS_CLASSES,
            ]"
            @click="select(option)"
          >
            <span
              class="mt-0.5 inline-flex size-4 shrink-0 items-center justify-center"
              :class="EXECUTION_MODE_INFO[option].colorClass"
            >
              <svg
                class="size-4 shrink-0"
                viewBox="0 0 16 16"
                fill="none"
                stroke="currentColor"
                stroke-width="1.6"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <path :d="EXECUTION_MODE_INFO[option].icon" />
              </svg>
            </span>
            <span class="flex min-w-0 flex-col">
              <span class="text-caption font-semibold text-ink">{{ EXECUTION_MODE_INFO[option].label }}</span>
              <span class="text-small text-muted">{{ EXECUTION_MODE_INFO[option].description }}</span>
            </span>
            <UiSelectionMark v-if="option === activeMode" />
          </button>
        </li>
      </ul>
    </div>

    <BypassWarning v-model:open="warningOpen" @accept="acceptWarning" />
  </div>
</template>
