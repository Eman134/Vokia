<script setup lang="ts">
import { onMounted, onUnmounted, ref, toRef } from 'vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import { useAnchoredPopover } from '../../ui/useAnchoredPopover'
import MicrophoneSilenceHelp from './MicrophoneSilenceHelp.vue'

const props = defineProps<{ anchor: HTMLElement | null }>()

// Quem usa monta este aviso só enquanto falta som: dispensado, ele volta apenas num novo silêncio.
const dismissed = ref(false)
const popover = ref<HTMLElement | null>(null)
const { style } = useAnchoredPopover(toRef(props, 'anchor'), popover, () => 'right')

function closeOnOutside(event: MouseEvent): void {
  const target = event.target as Node
  if (!props.anchor?.contains(target) && !popover.value?.contains(target)) dismissed.value = true
}

function closeOnEscape(event: KeyboardEvent): void {
  if (event.key === 'Escape') dismissed.value = true
}

onMounted(() => {
  document.addEventListener('mousedown', closeOnOutside)
  document.addEventListener('keydown', closeOnEscape)
})
onUnmounted(() => {
  document.removeEventListener('mousedown', closeOnOutside)
  document.removeEventListener('keydown', closeOnEscape)
})
</script>

<template>
  <Teleport to="body">
    <div
      v-if="!dismissed"
      ref="popover"
      :style="style"
      class="fixed z-50 flex w-72 items-start gap-1 overflow-y-auto rounded-md border border-line bg-surface p-3 shadow-paper"
      data-testid="mic-silence-popover"
    >
      <MicrophoneSilenceHelp class="min-w-0 flex-1" />
      <UiCloseButton @press="dismissed = true" />
    </div>
  </Teleport>
</template>
