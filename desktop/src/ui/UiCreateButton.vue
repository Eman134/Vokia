<script setup lang="ts">
import { TOOLBAR_BUTTON_CLASSES } from './handDrawn'
const props = defineProps<{ disabled?: boolean }>()
const emit = defineEmits<{ press: [] }>()

// Botão desabilitado ainda recebe click disparado por código; o guard impede o evento de sair.
function press() {
  if (props.disabled) return
  emit('press')
}
</script>

<template>
  <button type="button" :class="TOOLBAR_BUTTON_CLASSES" :disabled="disabled" @click="press">
    <svg
      width="15"
      height="15"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      stroke-width="1.6"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path d="M8 3.2v9.6M3.2 8h9.6" />
    </svg>
    <span><slot /></span>
  </button>
</template>
