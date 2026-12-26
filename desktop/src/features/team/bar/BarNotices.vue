<script setup lang="ts">
import { onUnmounted, ref, watch } from 'vue'
import { useElementHeight } from '../../../ui/useElementSize'
import Balloon from '../../balloon/Balloon.vue'
import BtwWindow from './BtwWindow.vue'
import { barNoticesHeight } from './barNoticesHeight'

const props = defineProps<{ docked: boolean }>()

const root = ref<HTMLElement | null>(null)
const height = useElementHeight(root)

watch(height, (next) => {
  if (props.docked) barNoticesHeight.value = next
})
onUnmounted(() => {
  if (props.docked) barNoticesHeight.value = 0
})
</script>

<template>
  <div ref="root" class="flex w-full flex-col items-center gap-3 empty:hidden">
    <Balloon />
    <BtwWindow />
  </div>
</template>
