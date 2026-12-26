<script setup lang="ts">
import { FileDown } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../../ui/UiIcon.vue'

const ICON_SIZE = 44
const BACKDROP_CLASSES = 'pointer-events-none fixed inset-0 z-60 flex items-center justify-center bg-overlay p-6 backdrop-blur-md'
const TARGET_CLASSES =
  'flex min-h-64 w-full max-w-lg flex-col items-center justify-center gap-3 rounded-md border-2 border-dashed border-ink-pen bg-surface px-8 py-10 text-center shadow-paper'

const { t } = useI18n()
</script>

<template>
  <Teleport to="body">
    <div :class="BACKDROP_CLASSES" data-testid="artifact-drop-overlay">
      <div :class="TARGET_CLASSES" role="status">
        <UiIcon :icon="FileDown" :size="ICON_SIZE" class="text-ink-pen" />
        <p class="text-card-title text-ink">{{ t('artifacts.drop.title') }}</p>
        <p class="text-pretty text-small text-muted">{{ t('artifacts.drop.hint') }}</p>
      </div>
    </div>
  </Teleport>
</template>
