<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { PanelRight } from 'lucide-vue-next'
import UiIcon from '../../ui/UiIcon.vue'

const { t } = useI18n()
</script>

<template>
  <span class="grid shrink-0 place-items-center text-faint" role="img" :aria-label="t('pages.opensInPanel')" :title="t('pages.opensInPanel')" data-testid="panel-mark">
    <UiIcon :icon="PanelRight" :size="12" />
  </span>
</template>
