<script setup lang="ts">
import UiModal from '../../ui/UiModal.vue'

defineProps<{ title: string }>()
const emit = defineEmits<{ close: [] }>()
</script>

<template>
  <UiModal :open="true" :title="title" size="md" initial-focus="first-input" body-class="flex flex-col gap-4" @close="emit('close')">
    <slot />
  </UiModal>
</template>
