<script setup lang="ts">
import UiSelectionMark from './UiSelectionMark.vue'
import { computed, nextTick, onBeforeUnmount, ref, useId, watch, type CSSProperties } from 'vue'
import { useI18n } from 'vue-i18n'

import { CONTROL_FOCUS_CLASSES } from './formControls'
import { INK_FOCUS_CLASSES, SELECTED_ROW_CLASSES } from './handDrawn'
const { t } = useI18n()
const props = withDefaults(
  defineProps<{
    modelValue: string
    options: readonly string[]
    placeholder?: string
    disabled?: boolean
    loading?: boolean
    refreshLabel?: string
    showRefresh?: boolean
    id?: string
  }>(),
  {
    placeholder: undefined,
    disabled: false,
    loading: false,
    refreshLabel: undefined,
    showRefresh: false,
    id: undefined,
  },
)
const resolvedRefreshLabel = computed(() => props.refreshLabel ?? t('ui.refresh'))

const emit = defineEmits<{
  'update:modelValue': [value: string]
  refresh: []
}>()

const LIST_MAX_HEIGHT_PX = 224
const LIST_GAP_PX = 4
const EDGE_GAP_PX = 8

const generatedId = useId()
const inputId = computed(() => props.id ?? `combobox-${generatedId}`)
const listboxId = computed(() => `${inputId.value}-listbox`)

const rootRef = ref<HTMLElement | null>(null)
const inputRef = ref<HTMLInputElement | null>(null)
const listboxRef = ref<HTMLUListElement | null>(null)
const isOpen = ref(false)
const activeIndex = ref(-1)
const filterActive = ref(false)
const dropdownStyle = ref<CSSProperties>({})

function updateDropdownPosition() {
  const el = inputRef.value
  if (!el) return
  const rect = el.getBoundingClientRect()
  const spaceBelow = window.innerHeight - rect.bottom
  const openUpward = spaceBelow < LIST_MAX_HEIGHT_PX + EDGE_GAP_PX && rect.top > spaceBelow
  const listWidth = Math.max(rect.width, listboxRef.value?.offsetWidth ?? 0)
  const left = Math.max(EDGE_GAP_PX, Math.min(rect.left, window.innerWidth - EDGE_GAP_PX - listWidth))
  const room = (openUpward ? rect.top : spaceBelow) - LIST_GAP_PX - EDGE_GAP_PX
  // Ancorada pela base ao abrir para cima: lista curta fica encostada no campo.
  dropdownStyle.value = {
    left: `${left}px`,
    minWidth: `${rect.width}px`,
    maxHeight: `${Math.min(LIST_MAX_HEIGHT_PX, room)}px`,
    ...(openUpward ? { bottom: `${window.innerHeight - rect.top + LIST_GAP_PX}px` } : { top: `${rect.bottom + LIST_GAP_PX}px` }),
  }
}

const filteredOptions = computed(() => {
  if (!filterActive.value) return props.options
  const query = props.modelValue.trim().toLowerCase()
  if (!query) return props.options
  return props.options.filter((option) => option.toLowerCase().includes(query))
})

const showDropdown = computed(
  () => !props.disabled && isOpen.value && (filteredOptions.value.length > 0 || props.loading),
)

const activeOptionId = computed(() =>
  showDropdown.value && activeIndex.value >= 0 && activeIndex.value < filteredOptions.value.length
    ? `${inputId.value}-option-${activeIndex.value}`
    : undefined,
)

watch(filteredOptions, (list) => {
  if (list.length === 0) {
    activeIndex.value = -1
  } else if (activeIndex.value >= list.length) {
    activeIndex.value = list.length - 1
  }
})

function openDropdown(enableFilter: boolean) {
  if (props.disabled) return
  filterActive.value = enableFilter
  isOpen.value = true
  const currentIdx = filteredOptions.value.indexOf(props.modelValue)
  activeIndex.value = currentIdx >= 0 ? currentIdx : filteredOptions.value.length > 0 ? 0 : -1
  void nextTick(updateDropdownPosition)
}

function closeDropdown() {
  isOpen.value = false
  activeIndex.value = -1
  filterActive.value = false
}

function toggleDropdown() {
  if (props.disabled) return
  if (isOpen.value) {
    closeDropdown()
  } else {
    openDropdown(false)
    inputRef.value?.focus()
  }
}

function onInput(event: Event) {
  const value = (event.target as HTMLInputElement).value
  emit('update:modelValue', value)
  if (!isOpen.value) {
    openDropdown(true)
  } else {
    filterActive.value = true
    activeIndex.value = filteredOptions.value.length > 0 ? 0 : -1
  }
}

function selectOption(option: string) {
  emit('update:modelValue', option)
  closeDropdown()
  inputRef.value?.focus()
}

function onKeydown(event: KeyboardEvent) {
  if (props.disabled) return

  if (event.key === 'ArrowDown') {
    event.preventDefault()
    if (!isOpen.value) {
      openDropdown(false)
      return
    }
    const len = filteredOptions.value.length
    if (len > 0) {
      activeIndex.value = activeIndex.value < len - 1 ? activeIndex.value + 1 : 0
    }
    return
  }

  if (event.key === 'ArrowUp') {
    event.preventDefault()
    if (!isOpen.value) {
      openDropdown(false)
      if (filteredOptions.value.length > 0) {
        activeIndex.value = filteredOptions.value.length - 1
      }
      return
    }
    const len = filteredOptions.value.length
    if (len > 0) {
      activeIndex.value = activeIndex.value > 0 ? activeIndex.value - 1 : len - 1
    }
    return
  }

  if (event.key === 'Enter') {
    if (showDropdown.value && activeIndex.value >= 0 && activeIndex.value < filteredOptions.value.length) {
      event.preventDefault()
      selectOption(filteredOptions.value[activeIndex.value])
    }
    return
  }

  if (event.key === 'Escape') {
    if (isOpen.value) {
      event.preventDefault()
      event.stopPropagation()
      closeDropdown()
    }
    return
  }

  if (event.key === 'Tab') {
    closeDropdown()
  }
}

function onFocusOut(event: FocusEvent) {
  const nextTarget = event.relatedTarget as Node | null
  if (nextTarget && (rootRef.value?.contains(nextTarget) || listboxRef.value?.contains(nextTarget))) return
  closeDropdown()
}

watch(showDropdown, (visible) => {
  if (visible) {
    void nextTick(updateDropdownPosition)
    window.addEventListener('scroll', updateDropdownPosition, true)
    window.addEventListener('resize', updateDropdownPosition)
  } else {
    window.removeEventListener('scroll', updateDropdownPosition, true)
    window.removeEventListener('resize', updateDropdownPosition)
  }
})

onBeforeUnmount(() => {
  window.removeEventListener('scroll', updateDropdownPosition, true)
  window.removeEventListener('resize', updateDropdownPosition)
})

function onRefresh() {
  if (props.disabled || props.loading) return
  emit('refresh')
}

const INPUT_CLASSES =
  `h-9 w-full min-w-0 rounded-md border border-line bg-surface pl-3 pr-9 text-control text-ellipsis text-ink placeholder:text-faint transition-[border-color,box-shadow] enabled:hover:border-faint ${CONTROL_FOCUS_CLASSES} disabled:cursor-not-allowed disabled:opacity-40`
const REFRESH_CLASSES =
  `inline-flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-md border border-line bg-surface text-muted enabled:hover:border-faint enabled:hover:bg-hover enabled:hover:text-ink ${INK_FOCUS_CLASSES} disabled:cursor-not-allowed disabled:opacity-40`
</script>

<template>
  <div ref="rootRef" class="flex items-center gap-2" @focusout="onFocusOut">
    <div class="relative min-w-0 flex-1">
      <input
        :id="inputId"
        ref="inputRef"
        type="text"
        role="combobox"
        autocomplete="off"
        :value="modelValue"
        :title="modelValue || undefined"
        :placeholder="placeholder"
        :disabled="disabled"
        :aria-disabled="disabled || undefined"
        :aria-expanded="showDropdown"
        aria-autocomplete="list"
        :aria-controls="listboxId"
        :aria-activedescendant="activeOptionId"
        :class="INPUT_CLASSES"
        @input="onInput"
        @focus="openDropdown(false)"
        @keydown="onKeydown"
      />
      <button
        type="button"
        tabindex="-1"
        :disabled="disabled"
        :aria-label="t('ui.toggleSuggestions')"
        class="absolute top-1/2 right-1.5 flex size-6 -translate-y-1/2 cursor-pointer items-center justify-center rounded-sm text-muted enabled:hover:text-ink disabled:cursor-not-allowed disabled:opacity-40"
        @mousedown.prevent
        @click="toggleDropdown"
      >
        <svg
          class="size-4 transition-transform"
          :class="showDropdown ? 'rotate-180' : ''"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="m6 9 6 6 6-6" />
        </svg>
      </button>

      <Teleport to="body">
        <ul
          v-if="showDropdown"
          :id="listboxId"
          ref="listboxRef"
          role="listbox"
          class="fixed z-[70] w-max max-w-[min(26rem,calc(100vw-1rem))] overflow-x-hidden overflow-y-auto rounded-md border border-line bg-surface py-1 shadow-paper"
          :style="dropdownStyle"
        >
          <li v-if="loading && filteredOptions.length === 0" class="px-3 py-1.5 text-caption text-muted">
            {{ t('common.loading') }}
          </li>
          <li
            v-for="(option, index) in filteredOptions"
            :id="`${inputId}-option-${index}`"
            :key="option"
            role="option"
            :aria-selected="option === modelValue"
            :title="option"
            :class="[
              'cursor-pointer truncate px-3 py-1.5 text-control',
              index === activeIndex ? 'bg-surface-2' : 'hover:bg-surface-2',
              option === modelValue ? SELECTED_ROW_CLASSES : 'text-ink',
            ]"
            @mousedown.prevent
            @mouseenter="activeIndex = index"
            @click="selectOption(option)"
          >
            {{ option }}
            <UiSelectionMark v-if="option === modelValue" />
          </li>
        </ul>
      </Teleport>
    </div>

    <button
      v-if="showRefresh"
      type="button"
      :disabled="disabled || loading"
      :aria-label="resolvedRefreshLabel"
      :title="resolvedRefreshLabel"
      :class="REFRESH_CLASSES"
      @click="onRefresh"
    >
      <svg
        class="size-3.5"
        :class="loading ? 'animate-spin' : ''"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="2"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <path d="M21 12a9 9 0 1 1-2.64-6.36" />
        <path d="M21 3v6h-6" />
      </svg>
    </button>
  </div>
</template>
