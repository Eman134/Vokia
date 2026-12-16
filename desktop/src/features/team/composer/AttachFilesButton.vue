<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'

withDefaults(defineProps<{ disabled: boolean; iconClass?: string }>(), { iconClass: 'size-3.5' })
const emit = defineEmits<{ press: [] }>()

const ATTACH_CLASSES = 'size-6.5 shrink-0 px-0! text-muted hover:text-ink'

const { t } = useI18n()
</script>

<template>
  <UiButton
    variant="quiet"
    size="sm"
    :class="ATTACH_CLASSES"
    :aria-label="t('team.composer.attachLabel')"
    :title="t('team.composer.attachLabel')"
    :disabled="disabled"
    @press="emit('press')"
  >
    <svg viewBox="0 0 24 24" :class="[iconClass, 'shrink-0']" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d="m21.4 11.1-9.2 9.2a6 6 0 0 1-8.5-8.5l9.2-9.2a4 4 0 0 1 5.7 5.7l-9.2 9.2a2 2 0 0 1-2.8-2.8l8.5-8.5" />
    </svg>
  </UiButton>
</template>
