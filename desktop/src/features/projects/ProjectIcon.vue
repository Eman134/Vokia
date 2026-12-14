<script setup lang="ts">
import { computed } from 'vue'
import { isCustomProjectImage, projectIconOf } from './projectIcons'
import { projectColorCss } from './projectColors'

const props = defineProps<{ icon: string; color?: string }>()

const isCustom = computed(() => isCustomProjectImage(props.icon))
const path = computed(() => projectIconOf(props.icon).path)
const colorStyle = computed(() =>
  props.color ? { color: projectColorCss(props.color) } : undefined,
)
</script>

<template>
  <img
    v-if="isCustom"
    :src="icon"
    alt=""
    class="rounded-full object-cover"
    aria-hidden="true"
  />
  <svg
    v-else
    viewBox="0 0 16 16"
    fill="currentColor"
    stroke="currentColor"
    stroke-width="1.4"
    stroke-linecap="round"
    stroke-linejoin="round"
    :style="colorStyle"
    aria-hidden="true"
  >
    <path :d="path" />
  </svg>
</template>
