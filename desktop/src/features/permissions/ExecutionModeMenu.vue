<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check } from 'lucide-vue-next'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useAnchoredPopover } from '../../ui/useAnchoredPopover'
import { EXECUTION_MODE_ICONS } from './executionModeIcons'
import { EXECUTION_MODES, EXECUTION_MODE_INFO, type ExecutionMode } from './executionModes'

const props = withDefaults(
  defineProps<{
    open: boolean
    activeMode: ExecutionMode
    placement?: 'up' | 'down'
    align?: 'left' | 'right'
    listId?: string
    anchor?: HTMLElement | null
    scopeLabel?: string
    canReset?: boolean
  }>(),
  {
    placement: 'up',
    align: 'right',
    anchor: null,
    scopeLabel: undefined,
    canReset: false,
  },
)

const emit = defineEmits<{
  select: [mode: ExecutionMode]
  reset: []
}>()

const { t } = useI18n()
const optionRefs = ref<HTMLElement[]>([])
const menuRef = ref<HTMLElement>()
const usePortal = computed(() => props.anchor !== null)
const anchored = useAnchoredPopover({
  anchor: () => props.anchor,
  panel: menuRef,
  active: () => usePortal.value && props.open,
  placement: () => props.placement,
  align: () => props.align,
  gap: 6,
  estimatedWidth: 288,
})

defineExpose({ menuRef })

watch(
  () => props.open,
  async (isOpen) => {
    if (!isOpen) return
    await nextTick()
    optionRefs.value[EXECUTION_MODES.indexOf(props.activeMode)]?.focus()
  },
)

function onListKeydown(event: KeyboardEvent): void {
  const delta = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0
  if (delta === 0) return
  event.preventDefault()
  const focused = optionRefs.value.findIndex((option) => option === document.activeElement)
  const count = EXECUTION_MODES.length
  optionRefs.value[(focused + delta + count) % count]?.focus()
}
</script>

<template>
  <Teleport to="body" :disabled="!usePortal">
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
        ref="menuRef"
        :class="[
          'z-50 w-72 rounded-md border border-line bg-surface p-1 shadow-paper',
          usePortal
            ? 'fixed'
            : [
                'absolute',
                align === 'left' ? 'left-0' : 'right-0',
                placement === 'down' ? 'top-full mt-1.5' : 'bottom-full mb-1.5',
              ],
        ]"
        :style="usePortal ? anchored.style.value : undefined"
      >
      <div
        v-if="scopeLabel || canReset"
        class="mb-1 flex items-center justify-between gap-2 border-b border-line px-2.5 py-1.5 text-tiny text-muted"
      >
        <span v-if="scopeLabel" class="truncate font-medium">{{ scopeLabel }}</span>
        <button
          v-if="canReset"
          type="button"
          class="ml-auto shrink-0 cursor-pointer text-tiny text-muted underline-offset-2 hover:text-ink hover:underline"
          :class="INK_FOCUS_CLASSES"
          @click="emit('reset')"
        >
          {{ t('permissions.executionMode.scope.resetToProject') }}
        </button>
      </div>
      <ul
        :id="listId"
        role="listbox"
        :aria-label="t('settings.executionModeLabel')"
        class="flex flex-col gap-0.5"
        data-testid="execution-mode-list"
        @keydown="onListKeydown"
      >
        <li v-for="option in EXECUTION_MODES" :key="option" role="presentation">
          <div v-if="option === 'bypass'" class="mx-1.5 my-1 h-px bg-line" aria-hidden="true" />
          <button
            ref="optionRefs"
            type="button"
            role="option"
            :aria-selected="option === activeMode"
            :data-testid="`execution-mode-option-${option}`"
            :class="[
              'group/item flex w-full cursor-pointer items-start gap-2.5 rounded-md px-2.5 py-2 text-left transition-colors duration-75',
              option === activeMode ? 'bg-surface-2' : 'hover:bg-hover/70',
              INK_FOCUS_CLASSES,
            ]"
            @click="emit('select', option)"
          >
            <component
              :is="EXECUTION_MODE_ICONS[option]"
              class="mt-0.5 size-4 shrink-0 transition-colors duration-75"
              :class="
                option === activeMode
                  ? EXECUTION_MODE_INFO[option].colorClass
                  : option === 'bypass'
                    ? 'text-muted group-hover/item:text-danger'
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
              :class="EXECUTION_MODE_INFO[option].colorClass"
              :stroke-width="1.75"
              aria-hidden="true"
            />
          </button>
        </li>
      </ul>
      </div>
    </Transition>
  </Teleport>
</template>
