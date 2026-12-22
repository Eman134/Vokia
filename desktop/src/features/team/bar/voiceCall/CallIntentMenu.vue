<script setup lang="ts">
import UiSelectionMark from '../../../../ui/UiSelectionMark.vue'
import { SELECTED_ROW_CLASSES } from '../../../../ui/handDrawn'
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { usePopoverMenu } from '../../../../ui/usePopoverMenu'
import { CALL_INTENTS, type CallIntent } from './callIntent'

const intent = defineModel<CallIntent>({ required: true })

const { t } = useI18n()
const root = ref<HTMLElement>()
const trigger = ref<HTMLButtonElement>()
const { open, close, onEscape, toggle } = usePopoverMenu(root, trigger)

function choose(next: CallIntent): void {
  intent.value = next
  close()
}
</script>

<template>
  <div ref="root" class="relative shrink-0" @keydown.esc="onEscape">
    <button
      ref="trigger"
      type="button"
      class="h-6.5 cursor-pointer rounded-full border border-line px-2 text-tiny font-medium text-muted hover:bg-hover hover:text-ink"
      aria-haspopup="menu"
      :aria-expanded="open"
      :title="t('voiceCall.modeLabel', { mode: t(`voiceCall.modes.${intent}`) })"
      data-testid="voice-call-mode"
      @click="toggle"
    >
      {{ t(`voiceCall.modes.${intent}`) }}
    </button>
    <div
      v-if="open"
      role="menu"
      class="absolute right-0 bottom-full z-50 mb-2 w-60 rounded-md border border-line bg-surface p-1 shadow-paper"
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
  </div>
</template>
