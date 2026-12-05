<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiSelect from '../../ui/UiSelect.vue'
import type { ModelTier } from '../team/teamApi'
import { useRoster } from '../team/useRoster'
import type { VokiaStepRouted } from '../team/events'
import { useStepRoutes } from './useStepRoutes'

const props = defineProps<{ projectId: number; itemId: string }>()

const AUTO_VALUE = 'auto'
const TIER_VALUES: readonly ModelTier[] = ['basic', 'intermediate', 'advanced']
const EFFORT_VALUES = ['low', 'medium', 'high', 'xhigh', 'max'] as const

const { t } = useI18n()
const store = useStepRoutes()
const roster = useRoster()
const routes = computed(() => store.routesOf(props.projectId, props.itemId))
const tierOptions = computed(() => [
  { label: t('routing.tier.auto'), value: AUTO_VALUE },
  ...TIER_VALUES.map((value) => ({ label: t(`routing.tier.${value}`), value })),
])

const effortOptions = computed(() => [
  { label: t('routing.tier.auto'), value: AUTO_VALUE },
  ...EFFORT_VALUES.map((value) => ({ label: t(`economy.config.effort.${value}`), value })),
])

function tierOf(route: VokiaStepRouted): string {
  return store.isOverridden(route) && route.tier !== null ? route.tier : AUTO_VALUE
}

function effortOf(route: VokiaStepRouted): string {
  return store.isOverridden(route) && route.effort !== null ? route.effort : AUTO_VALUE
}

function reasonsOf(reasons: readonly string[]): string {
  return reasons.map((reason) => t(`routing.reason.${reason}`)).join(' · ')
}
</script>

<template>
  <section v-if="routes.length > 0" class="flex flex-col gap-2" data-testid="step-routes">
    <h3 class="text-label font-semibold text-ink">{{ t('routing.heading') }}</h3>
    <ul class="flex flex-col gap-2">
      <li
        v-for="route in routes"
        :key="route.agent"
        class="flex flex-wrap items-center gap-x-3 gap-y-1 text-caption"
        :data-testid="`step-route-${route.agent}`"
      >
        <b class="font-semibold text-ink">{{ roster.nameOf(route.agent, projectId) }}</b>
        <code class="rounded-sm bg-surface-2 px-1.5 py-0.5 text-meta text-ink" data-testid="step-route-model">{{ route.model }}</code>
        <span class="rounded-sm bg-accent-soft px-1.5 py-0.5 text-tiny font-medium text-accent">{{ t(`routing.class.${route.class}`) }}</span>
        <span class="text-muted" data-testid="step-route-reason">{{ reasonsOf(route.reasons) }}</span>
        <UiSelect
          class="ml-auto w-44"
          :options="tierOptions"
          :model-value="tierOf(route)"
          :label="t('routing.chooseLabel', { agent: roster.nameOf(route.agent, projectId) })"
          :data-testid="`step-route-select-${route.agent}`"
          @update:model-value="(value) => store.choose(route, { tier: value === AUTO_VALUE ? null : (value as ModelTier) })"
        />
        <UiSelect
          class="w-36"
          :options="effortOptions"
          :model-value="effortOf(route)"
          :label="t('routing.effortChooseLabel', { agent: roster.nameOf(route.agent, projectId) })"
          :data-testid="`step-route-effort-${route.agent}`"
          @update:model-value="(value) => store.choose(route, { effort: value === AUTO_VALUE ? null : value })"
        />
      </li>
    </ul>
    <p v-if="store.error" role="alert" class="text-caption text-danger">{{ store.error }}</p>
  </section>
</template>
