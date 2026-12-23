<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import BypassWarning from '../../permissions/BypassWarning.vue'
import { EXECUTION_MODE_ICONS } from '../../permissions/executionModeIcons'
import ExecutionModeMenu from '../../permissions/ExecutionModeMenu.vue'
import { EXECUTION_MODE_INFO, type ExecutionMode } from '../../permissions/executionModes'
import { useActiveExecutionThread } from '../../permissions/useActiveExecutionThread'
import { useExecutionMode } from '../../permissions/useExecutionMode'
import UiButton from '../../../ui/UiButton.vue'

const open = defineModel<boolean>('open', { required: true })

const { t } = useI18n()

const store = useExecutionMode()
const activeThread = useActiveExecutionThread()
const projectId = activeThread.projectId
const threadKey = activeThread.threadKey
const mode = computed(() => store.modeForThread(threadKey.value, projectId.value))
const current = computed(() => EXECUTION_MODE_INFO[mode.value])
const currentIcon = computed(() => EXECUTION_MODE_ICONS[mode.value])
const buttonLabel = computed(() => t('team.executionMode.buttonLabel', { label: current.value.label }))
const warningOpen = ref(false)
const rootRef = ref<HTMLElement>()
const triggerRef = ref<{ $el: HTMLElement } | null>(null)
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
  if (threadKey.value !== null) {
    store.setForThread(threadKey.value, next, projectId.value)
  } else if (projectId.value !== null) {
    void store.set(projectId.value, next)
  }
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

function onKeydown(event: KeyboardEvent): void {
  if (open.value && event.key === 'Escape' && !event.defaultPrevented) close()
}

function onDocumentMouseDown(event: MouseEvent): void {
  if (open.value && event.target instanceof Node && !rootRef.value?.contains(event.target)) {
    open.value = false
  }
}

onMounted(() => {
  window.addEventListener('keydown', onKeydown)
  document.addEventListener('mousedown', onDocumentMouseDown)
})

onUnmounted(() => {
  if (modeAnimTimer !== null) clearTimeout(modeAnimTimer)
  window.removeEventListener('keydown', onKeydown)
  document.removeEventListener('mousedown', onDocumentMouseDown)
})
</script>

<template>
  <div v-if="projectId !== null || threadKey !== null" ref="rootRef" class="relative inline-flex items-center">
    <UiButton
      ref="triggerRef"
      variant="quiet"
      size="sm"
      class="relative w-7 px-0"
      :class="[mode === 'bypass' ? 'text-danger' : 'text-muted hover:text-ink', modeAnimating && 'mode-shake']"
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
      :open="open"
      :active-mode="mode"
      placement="up"
      align="left"
      :list-id="listId"
      @select="select"
    />
    <BypassWarning v-model:open="warningOpen" @accept="acceptWarning" />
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
