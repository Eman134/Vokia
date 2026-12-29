<script setup lang="ts">
import { nextTick, onMounted, ref } from 'vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import { useDismiss } from '../../ui/useDismiss'
import { useRestoreFocus } from '../../ui/useRestoreFocus'

defineProps<{ hideClose?: boolean }>()
const emit = defineEmits<{ close: [] }>()

const dialogRef = ref<HTMLElement>()

useRestoreFocus()
useDismiss({
  active: () => true,
  roots: () => [dialogRef.value],
  onOutside: () => {},
  onEscape: () => emit('close'),
})

onMounted(() => {
  void nextTick(() => dialogRef.value?.focus())
})
</script>

<template>
  <Teleport to="body">
  <!-- Gaveta lateral direita: mantém o canvas visível à esquerda enquanto o usuário configura nós e ligações. -->
  <div class="fixed inset-0 z-50 flex items-stretch justify-end bg-overlay/45 p-3" @click.self="emit('close')">
    <div
      ref="dialogRef"
      role="dialog"
      aria-modal="true"
      tabindex="-1"
      class="relative my-auto max-h-full w-112 max-w-full overflow-y-auto rounded-md shadow-bar focus:outline-none"
    >
      <UiCloseButton v-if="!hideClose" class="absolute right-3 top-3 z-10" @press="emit('close')" />
      <slot />
    </div>
  </div>
  </Teleport>
</template>
