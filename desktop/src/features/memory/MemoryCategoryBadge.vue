<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { MemoryCategory } from './learningApi'
import { CATEGORY_BADGE_BASE_CLASSES, CATEGORY_BADGE_TONES, categoryLabelKey } from './memoryCategory'

defineProps<{ category: MemoryCategory }>()
const { t } = useI18n()
</script>

<template>
  <span :class="[CATEGORY_BADGE_BASE_CLASSES, CATEGORY_BADGE_TONES[category]]">
    {{ t(categoryLabelKey(category)) }}
  </span>
</template>
