<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import BypassWarning from '../../permissions/BypassWarning.vue'
import { EXECUTION_MODE_ICONS } from '../../permissions/executionModeIcons'
import ExecutionModeMenu from '../../permissions/ExecutionModeMenu.vue'
import {
  DEFAULT_EXECUTION_MODE,
  EXECUTION_MODE_INFO,
  type ExecutionMode,
} from '../../permissions/executionModes'
import { useExecutionMode } from '../../permissions/useExecutionMode'
import { COMPOSER_LABEL_CLASSES } from '../../team/composer/composerLabel'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiTooltip from '../../../ui/UiTooltip.vue'

const props = withDefaults(
  defineProps<{
    projectId: number | null
    modelValue: ExecutionMode
    threadKey?: string | null
    placement?: 'up' | 'down'
  }>(),
  {
    threadKey: null,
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
        if (!props.threadKey) emit('update:modelValue', store.modeOf(id))
      })
    }
  },
  { immediate: true },
)

const activeMode = computed<ExecutionMode>(() => {
  if (props.threadKey) return store.modeForThread(props.threadKey, props.projectId)
  return props.projectId !== null ? store.modeOf(props.projectId) : props.modelValue || DEFAULT_EXECUTION_MODE
})
const current = computed(() => EXECUTION_MODE_INFO[activeMode.value])
const currentIcon = computed(() => EXECUTION_MODE_ICONS[activeMode.value])

function applyMode(next: ExecutionMode): void {
  emit('update:modelValue', next)
  if (props.threadKey) {
    store.setForThread(props.threadKey, next, props.projectId)
  } else if (props.projectId !== null) {
    void store.setProjectDefault(props.projectId, next)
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
    <UiTooltip :text="t('team.executionMode.buttonLabel', { label: current.label })">
      <button
        type="button"
        class="inline-flex cursor-pointer items-center gap-1.5 rounded-sm px-1.5 py-0.5 text-tiny font-medium transition-colors duration-75 hover:bg-hover hover:text-ink"
        :class="[
          activeMode === 'bypass' ? 'text-danger' : 'text-muted',
          open ? 'bg-hover text-ink' : '',
          INK_FOCUS_CLASSES,
        ]"
        :aria-label="t('team.executionMode.buttonLabel', { label: current.label })"
        aria-haspopup="listbox"
        :aria-expanded="open"
        @click="open = !open"
      >
        <component :is="currentIcon" class="size-3.5 shrink-0" :stroke-width="1.5" aria-hidden="true" />
        <span :class="['whitespace-nowrap', COMPOSER_LABEL_CLASSES]">{{ current.label }}</span>
      </button>
    </UiTooltip>

    <ExecutionModeMenu
      :open="open"
      :active-mode="activeMode"
      :placement="placement"
      align="right"
      @select="select"
    />

    <BypassWarning
      v-model:open="warningOpen"
      @accept="acceptWarning"
    />
  </div>
</template>
