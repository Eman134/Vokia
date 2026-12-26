<script setup lang="ts">
import { Plus } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiIcon from '../../ui/UiIcon.vue'
import ModalPanel from './ModalPanel.vue'
import { VIEW_COPY } from './orchestrationLabels'
import TeamPresetPicker from './TeamPresetPicker.vue'

const emit = defineEmits<{ blank: []; close: [] }>()
const { t } = useI18n()
</script>

<template>
  <ModalPanel :title="VIEW_COPY.newTeam" @close="emit('close')">
    <p class="text-small text-muted">{{ t('teamPresets.newFlowHint') }}</p>
    <TeamPresetPicker @applied="emit('close')" />
    <div class="flex justify-end">
      <UiButton variant="quiet" size="lg" data-testid="new-flow-blank" @press="emit('blank')">
        <UiIcon :icon="Plus" :size="14" />
        <span>{{ t('teamPresets.blank') }}</span>
      </UiButton>
    </div>
  </ModalPanel>
</template>
