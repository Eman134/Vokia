<script setup lang="ts">
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import { computed, nextTick, onMounted, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ECONOMY_LEVELS, useEconomy } from '../../usage/useEconomy'
import type { EconomyLevel } from '../../usage/economyApi'
import UiButton from '../../../ui/UiButton.vue'
import { INK_FOCUS_CLASSES, SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import { useAnchoredPopover } from '../../../ui/useAnchoredPopover'
import { useDismiss } from '../../../ui/useDismiss'
import { ECONOMY_ICON_PATH } from '../../usage/economyIcon'

const { t } = useI18n()
const OPTION_CLASSES = `flex w-full cursor-pointer items-start gap-2 rounded-md px-2.5 py-2 text-left ${INK_FOCUS_CLASSES}`

const store = useEconomy()
const open = ref(false)
const rootRef = ref<HTMLElement>()
const triggerRef = ref<{ $el: HTMLElement } | null>(null)
const panelRef = ref<HTMLElement>()
const optionRefs = ref<HTMLElement[]>([])
const listId = useId()
const buttonLabel = computed(() => t('economy.selectorLabel', { label: t(`economy.level.${store.level}.label`) }))
const anchored = useAnchoredPopover({
  anchor: () => rootRef.value,
  panel: panelRef,
  active: () => open.value,
  placement: () => 'up',
  align: () => 'left',
  gap: 8,
  estimatedWidth: 288,
})

watch(open, async (isOpen) => {
  if (!isOpen) return
  await nextTick()
  optionRefs.value[ECONOMY_LEVELS.indexOf(store.level)]?.focus()
})

function close(): void {
  open.value = false
  triggerRef.value?.$el.focus()
}

function select(level: EconomyLevel): void {
  close()
  void store.setLevel(level)
}

function onListKeydown(event: KeyboardEvent): void {
  const delta = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0
  if (delta === 0) return
  event.preventDefault()
  const focused = optionRefs.value.findIndex((option) => option === document.activeElement)
  const count = ECONOMY_LEVELS.length
  optionRefs.value[(focused + delta + count) % count]?.focus()
}

useDismiss({
  active: () => open.value,
  roots: () => [rootRef.value, panelRef.value],
  onOutside: () => (open.value = false),
  onEscape: close,
})

onMounted(() => {
  void store.load()
})
</script>

<template>
  <div ref="rootRef" class="relative inline-flex items-center">
    <UiButton
      ref="triggerRef"
      variant="quiet"
      size="sm"
      class="relative w-7 px-0"
      :class="store.economic ? 'text-ok' : 'text-muted'"
      :aria-label="buttonLabel"
      :title="buttonLabel"
      aria-haspopup="listbox"
      :aria-expanded="open"
      :aria-controls="open ? listId : undefined"
      :data-level="store.level"
      data-testid="economy-mode-selector"
      @press="open = !open"
    >
      <svg class="size-4 shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path :d="ECONOMY_ICON_PATH" />
      </svg>
    </UiButton>
    <Teleport to="body">
      <div v-if="open" ref="panelRef" class="fixed z-50" :style="anchored.style.value">
      <ul
        :id="listId"
        role="listbox"
        :aria-label="t('economy.listLabel')"
        class="flex w-72 flex-col gap-0.5 rounded-md border border-line bg-surface p-1.5 shadow-paper"
        data-testid="economy-mode-list"
        @keydown="onListKeydown"
      >
        <li v-for="level in ECONOMY_LEVELS" :key="level" role="presentation">
          <button
            ref="optionRefs"
            type="button"
            role="option"
            :aria-selected="level === store.level"
            :class="[OPTION_CLASSES, level === store.level ? SELECTED_ROW_CLASSES : 'hover:bg-surface-2']"
            :data-testid="`economy-mode-option-${level}`"
            @click="select(level)"
          >
            <span class="flex min-w-0 flex-col">
              <span class="text-caption font-semibold text-ink">{{ t(`economy.level.${level}.label`) }}</span>
              <span class="text-small text-muted">{{ t(`economy.level.${level}.description`) }}</span>
            </span>
            <UiSelectionMark v-if="level === store.level" />
          </button>
        </li>
      </ul>
    </div>
    </Teleport>
  </div>
</template>
