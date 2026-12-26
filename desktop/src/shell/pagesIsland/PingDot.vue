<script setup lang="ts">
import { useI18n } from 'vue-i18n'

const { t } = useI18n()
</script>

<template>
  <span class="pointer-events-none absolute top-0.5 right-0.5 size-2 animate-pulse rounded-full bg-accent ring-2 ring-surface motion-reduce:animate-none" role="status" :aria-label="t('pages.unseen')" data-testid="page-ping" />
</template>
