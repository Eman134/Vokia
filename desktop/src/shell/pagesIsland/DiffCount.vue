<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { BADGE_CLASSES } from '../topBar/topBarClasses'
import { useProjectPages } from './useProjectPages'

const { t } = useI18n()
const pages = useProjectPages()
</script>

<template>
  <span
    v-if="pages.changedFiles > 0"
    :class="[BADGE_CLASSES, 'shrink-0 bg-warn/20 text-warn-text']"
    :title="t('pages.changedFiles', { count: pages.changedFiles }, pages.changedFiles)"
    data-testid="project-pages-diff-count"
  >{{ pages.changedFiles }}</span>
</template>
