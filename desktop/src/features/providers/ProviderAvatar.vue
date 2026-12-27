<script setup lang="ts">
import { computed } from 'vue'
import ProviderIcon from './ProviderIcon.vue'

const ICON_RATIO = 4 / 7

const props = defineProps<{ providerId: string; label?: string; size: number }>()

const boxStyle = computed(() => ({ width: `${props.size}px`, height: `${props.size}px` }))
const iconSize = computed(() => Math.round(props.size * ICON_RATIO))
</script>

<template>
  <span
    class="inline-flex shrink-0 items-center justify-center rounded-full border border-line bg-surface"
    :style="boxStyle"
    :data-provider-avatar="providerId"
  >
    <ProviderIcon :provider-id="providerId" :label="label" :size="iconSize" />
  </span>
</template>
