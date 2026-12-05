<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiSelect from '../../ui/UiSelect.vue'
import UiSwitch from '../../ui/UiSwitch.vue'
import type { ModelTier } from '../team/teamApi'
import { STEP_CLASSES, fetchRoutingTable, saveRoutingTable, type RoutingTable, type StepClass } from './routingApi'

const KEEP_VALUE = 'keep'
const TIER_VALUES: readonly ModelTier[] = ['basic', 'intermediate', 'advanced']
const EFFORT_VALUES = ['low', 'medium', 'high'] as const

const { t } = useI18n()
const table = ref<RoutingTable | null>(null)
const error = ref<string | null>(null)

const tierOptions = computed(() => [
  { label: t('routing.tier.keep'), value: KEEP_VALUE },
  ...TIER_VALUES.map((value) => ({ label: t(`routing.tier.${value}`), value })),
])
const effortOptions = computed(() => [
  { label: t('routing.effort.keep'), value: KEEP_VALUE },
  ...EFFORT_VALUES.map((value) => ({ label: t(`routing.effort.${value}`), value })),
])

onMounted(async () => {
  try {
    table.value = await fetchRoutingTable()
  } catch (failure) {
    error.value = t('routing.readError', { error: String(failure) })
  }
})

async function persist(next: RoutingTable): Promise<void> {
  const previous = table.value
  table.value = next
  try {
    table.value = await saveRoutingTable(next)
    error.value = null
  } catch (failure) {
    table.value = previous
    error.value = t('routing.saveError', { error: String(failure) })
  }
}

function setEnabled(enabled: boolean): void {
  if (table.value) void persist({ ...table.value, enabled })
}

function setTier(stepClass: StepClass, value: string): void {
  if (!table.value) return
  const rule = { ...table.value[stepClass], tier: value === KEEP_VALUE ? null : (value as ModelTier) }
  void persist({ ...table.value, [stepClass]: rule })
}

function setEffort(stepClass: StepClass, value: string): void {
  if (!table.value) return
  const rule = { ...table.value[stepClass], effort: value === KEEP_VALUE ? null : value }
  void persist({ ...table.value, [stepClass]: rule })
}
</script>

<template>
  <div v-if="table" class="flex flex-col gap-2" data-testid="routing-table-editor">
    <UiSwitch
      :model-value="table.enabled"
      :label="t('routing.enabledLabel')"
      data-testid="routing-enabled-switch"
      @update:model-value="setEnabled"
    />
    <div
      v-for="stepClass in STEP_CLASSES"
      :key="stepClass"
      class="flex flex-wrap items-center gap-2"
      :data-testid="`routing-row-${stepClass}`"
    >
      <span class="w-24 text-caption font-semibold text-ink">{{ t(`routing.class.${stepClass}`) }}</span>
      <UiSelect
        class="w-44"
        :disabled="!table.enabled"
        :options="tierOptions"
        :model-value="table[stepClass].tier ?? KEEP_VALUE"
        :label="t('routing.tierLabel', { class: t(`routing.class.${stepClass}`) })"
        :data-testid="`routing-tier-${stepClass}`"
        @update:model-value="(value) => setTier(stepClass, value ?? KEEP_VALUE)"
      />
      <UiSelect
        class="w-36"
        :disabled="!table.enabled"
        :options="effortOptions"
        :model-value="table[stepClass].effort ?? KEEP_VALUE"
        :label="t('routing.effortLabel', { class: t(`routing.class.${stepClass}`) })"
        :data-testid="`routing-effort-${stepClass}`"
        @update:model-value="(value) => setEffort(stepClass, value ?? KEEP_VALUE)"
      />
    </div>
    <p v-if="error" role="alert" class="text-caption text-danger">{{ error }}</p>
  </div>
  <p v-else-if="error" role="alert" class="text-caption text-danger">{{ error }}</p>
</template>
