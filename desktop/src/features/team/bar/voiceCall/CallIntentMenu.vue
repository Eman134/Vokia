<script setup lang="ts">
import UiSelectionMark from '../../../../ui/UiSelectionMark.vue'
import { SELECTED_ROW_CLASSES } from '../../../../ui/handDrawn'
import { useAnchoredPopover } from '../../../../ui/useAnchoredPopover'
import { useDismiss } from '../../../../ui/useDismiss'
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { CALL_INTENTS, type CallIntent } from './callIntent'

const intent = defineModel<CallIntent>({ required: true })

const { t } = useI18n()
const open = ref(false)
const root = ref<HTMLElement>()
const trigger = ref<HTMLButtonElement>()
const menu = ref<HTMLElement>()
const anchored = useAnchoredPopover({
  anchor: () => trigger.value,
  panel: menu,
  active: () => open.value,
  placement: () => 'up',
  align: () => 'right',
  gap: 8,
  estimatedWidth: 240,
})

function close(): void {
  open.value = false
  trigger.value?.focus()
}

useDismiss({
  active: () => open.value,
  roots: () => [root.value, menu.value],
  onOutside: () => (open.value = false),
  onEscape: close,
})

function choose(next: CallIntent): void {
  intent.value = next
  close()
}
</script>

<template>
  <div ref="root" class="relative shrink-0">
    <button
      ref="trigger"
      type="button"
      class="h-6.5 cursor-pointer rounded-full border border-line px-2 text-tiny font-medium text-muted hover:bg-hover hover:text-ink"
      aria-haspopup="menu"
      :aria-expanded="open"
      :title="t('voiceCall.modeLabel', { mode: t(`voiceCall.modes.${intent}`) })"
      data-testid="voice-call-mode"
      @click="open = !open"
    >
      {{ t(`voiceCall.modes.${intent}`) }}
    </button>
    <Teleport to="body">
      <div
        v-if="open"
        ref="menu"
        role="menu"
        class="fixed z-50 w-60 rounded-md border border-line bg-surface p-1 shadow-paper"
        :style="anchored.style.value"
      >
        <button
          v-for="option in CALL_INTENTS"
          :key="option"
          type="button"
          role="menuitemradio"
          :aria-checked="option === intent"
          class="flex w-full cursor-pointer flex-col rounded-sm px-2 py-1.5 text-left hover:bg-surface-2"
          :class="option === intent ? SELECTED_ROW_CLASSES : ''"
          :data-testid="`voice-call-mode-${option}`"
          @click="choose(option)"
        >
          <span class="text-caption font-semibold text-ink">{{ t(`voiceCall.modes.${option}`) }}</span>
          <span class="text-tiny text-muted">{{ t(`voiceCall.modeHints.${option}`) }}</span>
          <UiSelectionMark v-if="option === intent" />
        </button>
      </div>
    </Teleport>
  </div>
</template>
