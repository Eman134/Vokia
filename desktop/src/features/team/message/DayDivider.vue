<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiLabelDivider from '../../../ui/UiLabelDivider.vue'
import { dayLabel } from './dayBreaks'

const props = defineProps<{ day: number; now: number }>()

const { t, locale } = useI18n()
const label = computed(() => dayLabel(props.day, props.now, locale.value, t))
</script>

<template>
  <UiLabelDivider class="py-2 text-tiny text-muted" role="separator" :aria-label="label" data-testid="day-divider">{{ label }}</UiLabelDivider>
</template>
