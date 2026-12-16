<script setup lang="ts">
import type { SettingsItem } from './configuracoesSample'
import LiveUsageRow from './row/LiveUsageRow.vue'
import MomentsRow from './row/MomentsRow.vue'
import SettingControl from './row/SettingControl.vue'
import SettingLabel from './row/SettingLabel.vue'
import SettingPanelRow from './row/SettingPanelRow.vue'
import { ROW_CLASSES } from './row/settingRowClasses'

const CONTROL_CLASSES = 'flex max-w-full flex-none flex-wrap items-center justify-end gap-2'

defineProps<{ item: SettingsItem }>()
</script>

<template>
  <div v-if="item.kind === 'group'" class="flex flex-col gap-0.5 pt-4 pb-1">
    <span class="text-small font-semibold text-muted">{{ item.label }}</span>
    <span v-if="item.hint" class="text-small text-muted">{{ item.hint }}</span>
  </div>
  <p v-else-if="item.kind === 'note'" class="pt-3 text-caption text-muted">{{ item.text }}</p>
  <LiveUsageRow v-else-if="item.kind === 'live-usage'" />
  <SettingPanelRow v-else-if="item.kind === 'panel'" :item="item" />
  <MomentsRow v-else-if="item.kind === 'moments'" />
  <div v-else :class="ROW_CLASSES">
    <SettingLabel :label="item.label" :hint="item.hint" />
    <div :class="CONTROL_CLASSES">
      <SettingControl :control="item.control" :label="item.label" />
    </div>
  </div>
</template>
