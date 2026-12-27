<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useProjectPages } from './useProjectPages'

const { t } = useI18n()
const pages = useProjectPages()
</script>

<template>
  <span
    v-if="pages.changedFiles > 0"
    class="pointer-events-none absolute top-0.5 right-0.5 size-2 rounded-full bg-warn ring-2 ring-surface"
    role="status"
    :aria-label="t('pages.changedFiles', { count: pages.changedFiles }, pages.changedFiles)"
    data-testid="diff-changes-ping"
  />
</template>
