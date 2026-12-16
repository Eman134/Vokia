<script setup lang="ts">
import { Pencil } from 'lucide-vue-next'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { ICON_BUTTON_CLASSES } from './handDrawn'
import UiIcon from './UiIcon.vue'

const { t } = useI18n()

const props = withDefaults(
  defineProps<{
    label?: string
    disabled?: boolean
  }>(),
  {
    label: undefined,
    disabled: false,
  },
)

const resolvedLabel = computed(() => props.label ?? t('common.edit'))
const emit = defineEmits<{ press: [] }>()
</script>

<template>
  <button
    type="button"
    :disabled="disabled"
    :aria-label="resolvedLabel"
    :title="resolvedLabel"
    :class="ICON_BUTTON_CLASSES"
    @click="emit('press')"
  >
    <UiIcon :icon="Pencil" :size="15" />
  </button>
</template>
