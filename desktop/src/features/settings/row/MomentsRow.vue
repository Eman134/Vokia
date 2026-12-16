<script setup lang="ts">
import { onMounted } from 'vue'
import { HAND_SELECTED_CLASSES } from '../../../ui/handDrawn'
import UiSwitch from '../../../ui/UiSwitch.vue'
import { MOMENT_DEFINITIONS, useMoments } from '../../balloon/useMoments'
import { ERROR_CLASSES } from './settingRowClasses'

const MOMENTS_CLASSES = 'grid grid-cols-1 gap-2 border-t border-line py-3 sm:grid-cols-3'
const MOMENT_CLASSES = 'flex items-center gap-2.5 rounded-md border px-3 py-2.5'
const MOMENT_OFF_CLASSES = 'border-line bg-surface'

const moments = useMoments()

onMounted(() => {
  if (!moments.loaded) void moments.load()
})
</script>

<template>
  <div :class="MOMENTS_CLASSES">
    <div v-for="moment in MOMENT_DEFINITIONS" :key="moment.kind" :class="[MOMENT_CLASSES, moments.preferences[moment.kind] ? HAND_SELECTED_CLASSES : MOMENT_OFF_CLASSES]">
      <div class="flex min-w-0 flex-1 flex-col gap-0.5">
        <span class="text-control">{{ moment.label }}</span>
        <span class="text-small text-muted">{{ moment.hint }}</span>
      </div>
      <UiSwitch :model-value="moments.preferences[moment.kind]" :label="moment.label" @update:model-value="moments.setEnabled(moment.kind, $event)" />
    </div>
    <p v-if="moments.saveError" role="alert" :class="ERROR_CLASSES">{{ moments.saveError }}</p>
  </div>
</template>
