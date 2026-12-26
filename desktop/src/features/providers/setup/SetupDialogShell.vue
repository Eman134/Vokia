<script setup lang="ts">
import UiModal from '../../../ui/UiModal.vue'

withDefaults(defineProps<{ title: string; sizeClasses?: string; layerClass?: string; testid?: string; closeOnBackdrop?: boolean }>(), {
  sizeClasses: undefined,
  layerClass: 'z-60',
  testid: undefined,
  closeOnBackdrop: true,
})
const emit = defineEmits<{ close: [] }>()
</script>

<template>
  <UiModal
    :open="true"
    :title="title"
    :z-index="layerClass === 'z-70' ? 'top' : layerClass === 'z-50' ? 'modal' : 'confirm'"
    :test-id="testid"
    :closable="true"
    :show-close-button="false"
    :close-on-backdrop="closeOnBackdrop"
    :dialog-class="sizeClasses"
    body-class="flex flex-col gap-4"
    @close="emit('close')"
  >
    <template v-if="$slots.subtitle" #subtitle>
      <slot name="subtitle" />
    </template>
    <template v-if="$slots.actions" #header-actions>
      <slot name="actions" />
    </template>
    <slot />
  </UiModal>
</template>
