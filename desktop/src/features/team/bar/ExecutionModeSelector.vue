<script setup lang="ts">
import { computed, onUnmounted, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import BypassWarning from '../../permissions/BypassWarning.vue'
import { EXECUTION_MODE_ICONS } from '../../permissions/executionModeIcons'
import ExecutionModeMenu from '../../permissions/ExecutionModeMenu.vue'
import { EXECUTION_MODE_INFO, type ExecutionMode } from '../../permissions/executionModes'
import { executionTargetScopeKey } from '../../permissions/executionTarget'
import { useActiveExecutionTarget } from '../../permissions/useActiveExecutionTarget'
import { useExecutionMode } from '../../permissions/useExecutionMode'
import UiButton from '../../../ui/UiButton.vue'
import { useDismiss } from '../../../ui/useDismiss'

const open = defineModel<boolean>('open', { required: true })

const { t } = useI18n()

const store = useExecutionMode()
const { target, projectId } = useActiveExecutionTarget()
const mode = computed(() => (target.value ? store.modeForTarget(target.value) : store.modeOf(projectId.value)))
const current = computed(() => EXECUTION_MODE_INFO[mode.value])
const currentIcon = computed(() => EXECUTION_MODE_ICONS[mode.value])
const buttonLabel = computed(() => t('team.executionMode.buttonLabel', { label: current.value.label }))
const scopeLabel = computed(() => t(executionTargetScopeKey(target.value)))
const canReset = computed(() => target.value !== null && store.hasScreenOverride(target.value))
const warningOpen = ref(false)
const rootRef = ref<HTMLElement>()
const triggerRef = ref<{ $el: HTMLElement } | null>(null)
const menuCompRef = ref<{ menuRef: HTMLElement | undefined } | null>(null)
const listId = useId()
const modeAnimating = ref(false)
let modeAnimTimer: ReturnType<typeof setTimeout> | null = null

watch(mode, (next, prev) => {
  if (prev === undefined || next === prev) return
  modeAnimating.value = true
  if (modeAnimTimer !== null) clearTimeout(modeAnimTimer)
  modeAnimTimer = setTimeout(() => {
    modeAnimating.value = false
    modeAnimTimer = null
  }, 650)
})

watch(
  projectId,
  (id) => {
    if (id !== null) void store.load(id)
  },
  { immediate: true },
)

function close(): void {
  open.value = false
  triggerRef.value?.$el.focus()
}

function applyMode(next: ExecutionMode): void {
  if (target.value !== null) store.setForTarget(target.value, next)
}

function resetMode(): void {
  close()
  if (target.value !== null) store.clearScreenOverride(target.value)
}

function select(next: ExecutionMode): void {
  close()
  if (next === mode.value) return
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
  onEscape: close,
})

onUnmounted(() => {
  if (modeAnimTimer !== null) clearTimeout(modeAnimTimer)
})
</script>

<template>
  <div v-if="target !== null" ref="rootRef" class="relative inline-flex items-center">
    <UiButton
      ref="triggerRef"
      variant="quiet"
      size="sm"
      class="relative w-7 px-0"
      :class="[current.colorClass, modeAnimating && 'mode-shake']"
      :aria-label="buttonLabel"
      :title="buttonLabel"
      aria-haspopup="listbox"
      :aria-expanded="open"
      :aria-controls="open ? listId : undefined"
      :data-mode="mode"
      data-testid="execution-mode-selector"
      @press="open = !open"
    >
      <component :is="currentIcon" class="size-4 shrink-0" :stroke-width="1.5" aria-hidden="true" />
    </UiButton>
    <ExecutionModeMenu
      ref="menuCompRef"
      :open="open"
      :active-mode="mode"
      placement="up"
      align="left"
      :list-id="listId"
      :anchor="rootRef"
      :scope-label="scopeLabel"
      :can-reset="canReset"
      @select="select"
      @reset="resetMode"
    />
    <BypassWarning v-model:open="warningOpen" scope="screen" @accept="acceptWarning" />
  </div>
</template>

<style scoped>
@keyframes mode-shake {
  0%, 100% {
    transform: translateX(0) rotate(0deg);
  }
  20% {
    transform: translateX(-2px) rotate(-6deg);
  }
  40% {
    transform: translateX(2px) rotate(6deg);
  }
  60% {
    transform: translateX(-1.5px) rotate(-4deg);
  }
  80% {
    transform: translateX(1.5px) rotate(4deg);
  }
}

.mode-shake {
  animation: mode-shake 0.45s ease-in-out;
}

@media (prefers-reduced-motion: reduce) {
  .mode-shake {
    animation: none;
  }
}
</style>
