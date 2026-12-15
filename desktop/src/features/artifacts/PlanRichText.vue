<script setup lang="ts">
import { computed } from 'vue'
import MarkdownText from '../team/MarkdownText.vue'
import { enrichPlanInlineMarkdown } from './planInlineFormat'

const props = defineProps<{ text: string }>()
const enriched = computed(() => enrichPlanInlineMarkdown(props.text))
</script>

<template>
  <MarkdownText
    :text="enriched"
    class="gap-1.5 text-small leading-note [&_code]:border [&_code]:border-line/80 [&_code]:bg-surface-2 [&_code]:px-1.5 [&_code]:py-0.5 [&_code]:text-meta [&_p]:m-0"
  />
</template>
