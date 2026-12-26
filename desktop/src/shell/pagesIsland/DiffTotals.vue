<script setup lang="ts">
import { computed } from 'vue'
import { useProjectPages } from './useProjectPages'

const MINUS_SIGN = '\u2212'

const pages = useProjectPages()
const totals = computed(() => {
  const value = pages.git.totals
  return value && value.additions + value.deletions > 0 ? value : null
})
</script>

<template>
  <span v-if="totals" class="shrink-0 text-tiny tabular-nums" data-testid="project-pages-diff-totals">
    <span class="text-ok">+{{ totals.additions }}</span> <span class="text-danger">{{ MINUS_SIGN }}{{ totals.deletions }}</span>
  </span>
</template>
