<script setup lang="ts">
import { useI18n } from 'vue-i18n'

const { t } = useI18n()
</script>

<template>
  <div class="flex items-center gap-3">
    <span class="inline-flex items-center gap-1">
      <span class="size-2.5 rounded-sm bg-muted/45" aria-hidden="true" />
      <span class="text-ink">{{ t('usage.analytics.humanEst') }}</span>
    </span>
    <span class="inline-flex items-center gap-1">
      <span class="size-2.5 rounded-sm bg-ok" aria-hidden="true" />
      <span class="text-ink">{{ t('usage.analytics.aiReal') }}</span>
    </span>
  </div>
</template>
