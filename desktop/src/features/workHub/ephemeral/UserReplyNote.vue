<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import MarkdownText from '../../team/MarkdownText.vue'

defineProps<{ text: string }>()

const { t } = useI18n()
</script>

<template>
  <div class="my-0.5 flex w-fit max-w-full min-w-0 flex-col gap-0.5 rounded-md bg-accent-soft px-3 py-2" data-testid="ephemeral-user-reply">
    <span class="text-tiny font-medium text-muted">{{ t('workHub.replyToYou') }}</span>
    <div class="min-w-0 text-body text-ink">
      <MarkdownText :text="text" agent-mentions />
    </div>
  </div>
</template>
