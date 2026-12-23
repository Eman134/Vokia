<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch, type Component } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, ClipboardList, Hand, ShieldCheck, Zap } from 'lucide-vue-next'
import BypassWarning from '../../permissions/BypassWarning.vue'
import {
  DEFAULT_EXECUTION_MODE,
  EXECUTION_MODES,
  EXECUTION_MODE_INFO,
  type ExecutionMode,
} from '../../permissions/executionModes'
import { useExecutionMode } from '../../permissions/useExecutionMode'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiTooltip from '../../../ui/UiTooltip.vue'

const MODE_ICONS: Record<ExecutionMode, Component> = {
  planejamento: ClipboardList,
  manual: Hand,
  auto: ShieldCheck,
  bypass: Zap,
}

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
const currentIcon = computed(() => MODE_ICONS[activeMode.value])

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
        <span class="whitespace-nowrap">{{ current.label }}</span>
      </button>
    </UiTooltip>

    <Transition
      enter-active-class="transition duration-120 ease-out"
      enter-from-class="opacity-0 scale-98 translate-y-1"
      enter-to-class="opacity-100 scale-100 translate-y-0"
      leave-active-class="transition duration-80 ease-in"
      leave-from-class="opacity-100 scale-100 translate-y-0"
      leave-to-class="opacity-0 scale-98 translate-y-1"
    >
      <div
        v-if="open"
        :class="[
          'absolute right-0 z-50 w-72 rounded-md border border-line bg-surface p-1 shadow-paper',
          placement === 'down' ? 'top-full mt-1.5' : 'bottom-full mb-1.5',
        ]"
      >
        <ul role="listbox" :aria-label="t('settings.executionModeLabel')" class="flex flex-col gap-0.5">
          <li v-for="option in EXECUTION_MODES" :key="option" role="presentation">
            <div v-if="option === 'bypass'" class="mx-1.5 my-1 h-px bg-line" aria-hidden="true" />
            <button
              type="button"
              role="option"
              :aria-selected="option === activeMode"
              :class="[
                'group/item flex w-full cursor-pointer items-start gap-2.5 rounded-md px-2.5 py-2 text-left transition-colors duration-75',
                option === activeMode ? 'bg-surface-2' : 'hover:bg-hover/70',
                INK_FOCUS_CLASSES,
              ]"
              @click="select(option)"
            >
              <component
                :is="MODE_ICONS[option]"
                class="mt-0.5 size-4 shrink-0 transition-colors duration-75"
                :class="
                  option === 'bypass'
                    ? 'text-muted group-hover/item:text-danger'
                    : option === activeMode
                      ? 'text-ink'
                      : 'text-muted group-hover/item:text-ink'
                "
                :stroke-width="1.5"
                aria-hidden="true"
              />
              <span class="flex min-w-0 flex-1 flex-col gap-0.5">
                <span
                  class="text-caption leading-tight font-medium tracking-tight"
                  :class="option === 'bypass' ? 'text-ink group-hover/item:text-danger' : 'text-ink'"
                >
                  {{ EXECUTION_MODE_INFO[option].label }}
                </span>
                <span class="text-tiny leading-snug text-muted">
                  {{ EXECUTION_MODE_INFO[option].description }}
                </span>
              </span>
              <Check
                v-if="option === activeMode"
                class="mt-0.5 size-3.5 shrink-0"
                :class="option === 'bypass' ? 'text-danger' : 'text-ink'"
                :stroke-width="1.75"
                aria-hidden="true"
              />
            </button>
          </li>
        </ul>
      </div>
    </Transition>

    <BypassWarning
      v-model:open="warningOpen"
      @accept="acceptWarning"
    />
  </div>
</template>
