<script setup lang="ts">
import { ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import CommandAllowlistEditor from '../../permissions/CommandAllowlistEditor.vue'
import RoutingTableEditor from '../../routing/RoutingTableEditor.vue'
import EconomyConfigEditor from '../../usage/EconomyConfigEditor.vue'
import type { SettingsItem } from '../configuracoesSample'
import SettingLabel from './SettingLabel.vue'
import { ROW_CLASSES } from './settingRowClasses'

const PANEL_BODY_CLASSES = 'mb-3 rounded-md bg-surface-2/60 p-4'
const PANEL_EDITORS = { 'routing-table': RoutingTableEditor, 'economy-config': EconomyConfigEditor, 'command-allowlist': CommandAllowlistEditor }

defineProps<{ item: Extract<SettingsItem, { kind: 'panel' }> }>()

const { t } = useI18n()
const open = ref(false)
const bodyId = useId()
</script>

<template>
  <div :data-testid="`settings-panel-${item.editor}`">
    <div :class="ROW_CLASSES">
      <SettingLabel :label="item.label" :hint="item.hint" />
      <UiButton variant="quiet" size="sm" :aria-expanded="open" :aria-controls="bodyId" @press="open = !open">
        {{ open ? t('settings.panelClose') : t('settings.panelOpen') }}
      </UiButton>
    </div>
    <div v-if="open" :id="bodyId" :class="PANEL_BODY_CLASSES">
      <component :is="PANEL_EDITORS[item.editor]" />
    </div>
  </div>
</template>
