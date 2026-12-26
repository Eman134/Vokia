<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { FolderPlus, LayoutGrid, SquarePen } from 'lucide-vue-next'
import UiIcon from '../../../ui/UiIcon.vue'
import VokiaMascot from '../../brand/VokiaMascot.vue'
import { useUserProfile } from '../../profile/useUserProfile'
import StepHeading from './StepHeading.vue'

const MASCOT_SIZE = 72
const ICON_SIZE = 16
const OVERVIEW = [
  { id: 'thread', icon: SquarePen },
  { id: 'project', icon: FolderPlus },
  { id: 'pages', icon: LayoutGrid },
] as const

const { t } = useI18n()
const profile = useUserProfile()
const title = computed(() => (profile.name ? t('onboarding.ready.titleNamed', { name: profile.name }) : t('onboarding.ready.title')))
</script>

<template>
  <div class="flex w-full flex-col gap-6">
    <StepHeading :title="title" :text="t('onboarding.ready.text')">
      <template #mascot>
        <VokiaMascot look="animado" :size="MASCOT_SIZE" />
      </template>
    </StepHeading>
    <ol class="m-0 flex list-none flex-col gap-3 p-0" data-testid="onboarding-overview">
      <li v-for="item in OVERVIEW" :key="item.id" class="flex items-start gap-3">
        <UiIcon :icon="item.icon" :size="ICON_SIZE" class="mt-0.5 shrink-0 text-accent" />
        <span class="flex min-w-0 flex-col gap-0.5">
          <span class="text-control font-semibold text-ink">{{ t(`onboarding.ready.overview.${item.id}.title`) }}</span>
          <span class="text-caption leading-relaxed text-muted">{{ t(`onboarding.ready.overview.${item.id}.text`) }}</span>
        </span>
      </li>
    </ol>
  </div>
</template>
