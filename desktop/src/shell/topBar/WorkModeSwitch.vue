<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useNavigation } from '../useNavigation'

const MODES = [
  { page: 'conversas', labelKey: 'app.topBar.feedMode' },
  { page: 'live-canvas', labelKey: 'app.topBar.canvasMode' },
] as const
const MODE_BUTTON_CLASSES = `cursor-pointer rounded-sm px-2 py-0.5 text-tiny font-medium transition-colors ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const navigation = useNavigation()
</script>

<template>
  <div
    role="group"
    :aria-label="t('app.topBar.switchPage')"
    data-testid="topbar-work-mode-switch"
    class="mr-1 inline-flex h-7 items-center gap-0.5 rounded-md border border-line bg-surface-2 p-0.5"
  >
    <button
      v-for="mode in MODES"
      :key="mode.page"
      type="button"
      :aria-pressed="navigation.page === mode.page"
      :class="[MODE_BUTTON_CLASSES, navigation.page === mode.page ? 'bg-surface-2 font-semibold text-ink' : 'text-muted hover:text-ink']"
      @click="navigation.goTo(mode.page)"
    >
      {{ t(mode.labelKey) }}
    </button>
  </div>
</template>
