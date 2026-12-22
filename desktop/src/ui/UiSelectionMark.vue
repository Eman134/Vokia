<script setup lang="ts">
import { SELECTION_MARK_CLASSES } from './handDrawn'
import UiHandLine from './UiHandLine.vue'
</script>

<template>
  <UiHandLine draw :class="SELECTION_MARK_CLASSES" />
</template>
