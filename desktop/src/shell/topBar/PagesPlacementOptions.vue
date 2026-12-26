<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { Check, Eye, EyeOff } from 'lucide-vue-next'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiIcon from '../../ui/UiIcon.vue'
import { VISIBLE_PROJECT_TOOLS } from '../railNav'
import { PAGES_PLACEMENTS, useShellLayout } from '../useShellLayout'

const ROW_CLASSES = `flex w-full cursor-pointer items-center gap-2 rounded-sm px-1.5 py-1 text-left text-small text-ink transition-colors hover:bg-hover ${INK_FOCUS_CLASSES}`
const HEADING_CLASSES = 'px-1.5 pt-1.5 pb-1 text-tiny font-medium text-muted'

const { t } = useI18n()
const layout = useShellLayout()

const isHidden = (page: string) => layout.hiddenPages.includes(page)
const visibilityLabel = (page: string, label: string) => t(isHidden(page) ? 'pages.showPage' : 'pages.hidePage', { page: label })
</script>

<template>
  <div role="radiogroup" :aria-label="t('pages.placementTitle')">
    <p :class="HEADING_CLASSES">{{ t('pages.placementTitle') }}</p>
    <button
      v-for="placement in PAGES_PLACEMENTS"
      :key="placement"
      type="button"
      role="radio"
      :aria-checked="layout.pagesPlacement === placement"
      :data-testid="`pages-placement-${placement}`"
      :class="ROW_CLASSES"
      @click="layout.patch({ pagesPlacement: placement })"
    >
      <span class="flex min-w-0 flex-1 flex-col">
        <span>{{ t(`pages.placement.${placement}`) }}</span>
        <span class="text-tiny text-muted">{{ t(`pages.placementHint.${placement}`) }}</span>
      </span>
      <Check v-if="layout.pagesPlacement === placement" class="size-3.5 shrink-0 text-accent" />
    </button>
  </div>
  <template v-if="layout.pagesPlacement !== 'hidden'">
    <p :class="HEADING_CLASSES">{{ t('pages.visibleTitle') }}</p>
    <button
      v-for="item in VISIBLE_PROJECT_TOOLS"
      :key="item.page"
      type="button"
      :data-testid="`page-visibility-${item.page}`"
      :aria-pressed="!isHidden(item.page)"
      :aria-label="visibilityLabel(item.page, item.label)"
      :title="visibilityLabel(item.page, item.label)"
      :class="[ROW_CLASSES, isHidden(item.page) && 'text-faint']"
      @click="layout.togglePageVisibility(item.page)"
    >
      <UiIcon :icon="item.icon" :size="14" class="shrink-0" />
      <span class="min-w-0 flex-1 truncate">{{ item.label }}</span>
      <UiIcon :icon="isHidden(item.page) ? EyeOff : Eye" :size="13" class="shrink-0 text-muted" />
    </button>
  </template>
</template>
