<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import BypassWarning from '../../permissions/BypassWarning.vue'
import { EXECUTION_MODE_ICONS } from '../../permissions/executionModeIcons'
import ExecutionModeMenu from '../../permissions/ExecutionModeMenu.vue'
import {
  EXECUTION_MODE_INFO,
  type ExecutionMode,
} from '../../permissions/executionModes'
import type { ExecutionTarget } from '../../permissions/executionTarget'
import { useExecutionMode } from '../../permissions/useExecutionMode'
import { COMPOSER_LABEL_CLASSES } from '../../team/composer/composerLabel'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiTooltip from '../../../ui/UiTooltip.vue'
import { useDismiss } from '../../../ui/useDismiss'

// Com `target` o modo vale só naquela tela; sem ele, a escolha é o padrão do projeto.
const props = withDefaults(
  defineProps<{
    projectId: number | null
    target?: ExecutionTarget | null
    placement?: 'up' | 'down'
  }>(),
  {
    target: null,
    placement: 'up',
  },
)

const { t } = useI18n()
const store = useExecutionMode()
const open = ref(false)
const warningOpen = ref(false)
const rootRef = ref<HTMLElement | null>(null)
const menuCompRef = ref<{ menuRef: HTMLElement | undefined } | null>(null)

watch(
  () => props.projectId,
  (id) => {
    if (id !== null) void store.load(id)
  },
  { immediate: true },
)

const activeMode = computed<ExecutionMode>(() =>
  props.target ? store.modeForTarget(props.target) : store.modeOf(props.projectId),
)
const current = computed(() => EXECUTION_MODE_INFO[activeMode.value])
const currentIcon = computed(() => EXECUTION_MODE_ICONS[activeMode.value])

function applyMode(next: ExecutionMode): void {
  if (props.target) store.setForTarget(props.target, next)
  else if (props.projectId !== null) void store.setProjectDefault(props.projectId, next)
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

useDismiss({
  active: () => open.value,
  roots: () => [rootRef.value, menuCompRef.value?.menuRef],
  onOutside: () => (open.value = false),
  onEscape: () => (open.value = false),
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
      ref="menuCompRef"
      :open="open"
      :active-mode="activeMode"
      :placement="placement"
      align="right"
      :anchor="rootRef"
      @select="select"
    />

    <BypassWarning
      v-model:open="warningOpen"
      @accept="acceptWarning"
    />
  </div>
</template>
