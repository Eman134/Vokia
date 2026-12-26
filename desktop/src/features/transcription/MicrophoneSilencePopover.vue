<script setup lang="ts">
import { computed, ref } from 'vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import { useAnchoredPopover } from '../../ui/useAnchoredPopover'
import MicrophoneSilenceHelp from './MicrophoneSilenceHelp.vue'
import { useDismiss } from '../../ui/useDismiss'

const props = defineProps<{ anchor?: HTMLElement | null; inline?: boolean }>()

// Quem usa monta este aviso só enquanto falta som: dispensado, ele volta apenas num novo silêncio.
const dismissed = ref(false)
const popover = ref<HTMLElement | null>(null)
const { style } = useAnchoredPopover(computed(() => (props.inline ? null : (props.anchor ?? null))), popover, () => 'right')

useDismiss({
  active: () => !dismissed.value,
  roots: () => [props.anchor, popover.value],
  onOutside: () => (dismissed.value = true),
  onEscape: () => (dismissed.value = true),
})
</script>

<template>
  <Teleport to="body" :disabled="inline">
    <div
      v-if="!dismissed"
      ref="popover"
      :style="style"
      class="flex w-72 items-start gap-1 overflow-y-auto rounded-md border border-line bg-surface p-3 shadow-paper"
      :class="inline ? 'pointer-events-auto shrink-0' : 'fixed z-50'"
      data-testid="mic-silence-popover"
    >
      <MicrophoneSilenceHelp class="min-w-0 flex-1" />
      <UiCloseButton @press="dismissed = true" />
    </div>
  </Teleport>
</template>
