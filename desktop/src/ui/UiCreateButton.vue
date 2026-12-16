<script setup lang="ts">
import { Plus } from 'lucide-vue-next'
import { TOOLBAR_BUTTON_CLASSES } from './handDrawn'
import UiIcon from './UiIcon.vue'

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
    <UiIcon :icon="Plus" :size="15" />
    <span><slot /></span>
  </button>
</template>
