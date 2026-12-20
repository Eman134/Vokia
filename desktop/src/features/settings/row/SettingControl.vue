<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRail } from '../../../shell/useRail'
import UiSegmented from '../../../ui/UiSegmented.vue'
import UiSelect from '../../../ui/UiSelect.vue'
import ThemeSwitch from '../../theme/ThemeSwitch.vue'
import type { UpdateIntervalHours } from '../../updater/updaterSchedule'
import { useUpdater } from '../../updater/useUpdater'
import type { SettingsControl } from '../configuracoesSample'
import ActionBarControl, { type ActionBarControlKind } from './ActionBarControl.vue'
import AppLanguageControl from './AppLanguageControl.vue'
import AppVersionControl from './AppVersionControl.vue'
import ChoiceSettingControl from './ChoiceSettingControl.vue'
import ContinuationMaxCountControl from './ContinuationMaxCountControl.vue'
import EconomyControl from './EconomyControl.vue'
import EraseDataControl from './EraseDataControl.vue'
import ExecutionModeControl from './ExecutionModeControl.vue'
import { isChoiceSetting } from './persistedSettings'
import SettingActionsControl from './SettingActionsControl.vue'
import StaticSettingControl, { type StaticControl } from './StaticSettingControl.vue'

const ACTION_BAR_KINDS: readonly string[] = ['actionbar-mode', 'actionbar-show-flame', 'actionbar-show-steps', 'balloon-duration', 'prototype-assemble'] satisfies ActionBarControlKind[]
const STATIC_KINDS: readonly string[] = ['code', 'keys'] satisfies StaticControl['kind'][]

const props = defineProps<{ control: SettingsControl; label: string }>()

const { t } = useI18n()
const rail = useRail()
const updater = useUpdater()
const railModeOptions = computed(() => [
  { label: t('settings.sections.general.railExpanded'), value: 'expanded' },
  { label: t('settings.sections.general.railCollapsed'), value: 'collapsed' },
])
const updateIntervalOptions = computed(() => [
  { label: t('updater.toast.interval1h'), value: '1' },
  { label: t('updater.toast.interval4h'), value: '4' },
  { label: t('updater.toast.interval12h'), value: '12' },
  { label: t('updater.toast.interval24h'), value: '24' },
  { label: t('updater.toast.intervalOff'), value: '0' },
])
const kind = computed(() => props.control.kind)
</script>

<template>
  <ThemeSwitch v-if="kind === 'theme'" />
  <UiSegmented
    v-else-if="kind === 'rail-mode'"
    :options="railModeOptions"
    :model-value="rail.requested ? 'expanded' : 'collapsed'"
    :label="label"
    @update:model-value="rail.setExpanded($event === 'expanded')"
  />
  <AppVersionControl v-else-if="kind === 'app-version'" />
  <AppLanguageControl v-else-if="kind === 'app-language'" :label="label" />
  <ActionBarControl v-else-if="ACTION_BAR_KINDS.includes(kind)" :kind="kind as ActionBarControlKind" :label="label" />
  <UiSelect
    v-else-if="kind === 'update-check-interval'"
    :options="updateIntervalOptions"
    :model-value="String(updater.checkIntervalHours)"
    :label="label"
    @update:model-value="updater.setCheckIntervalHours(Number($event) as UpdateIntervalHours)"
  />
  <ChoiceSettingControl v-else-if="isChoiceSetting(kind)" :kind="kind" :label="label" />
  <ExecutionModeControl v-else-if="kind === 'execution-mode'" />
  <EconomyControl v-else-if="kind === 'economy-level'" field="level" />
  <EconomyControl v-else-if="kind === 'economy-auto'" field="auto" />
  <ContinuationMaxCountControl v-else-if="kind === 'continuation-max-count'" :label="label" />
  <EraseDataControl v-else-if="kind === 'erase-data'" />
  <SettingActionsControl v-else-if="control.kind === 'actions'" :actions="control.actions" />
  <StaticSettingControl v-else-if="STATIC_KINDS.includes(kind)" :control="control as StaticControl" />
</template>
