<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoster } from '../useRoster'
import InvalidModelModal from '../../agents/InvalidModelModal.vue'
import { invalidModelAgentId } from '../../agents/invalidModelError'
import { useNavigation } from '../../../shell/useNavigation'

const props = defineProps<{ message: string }>()

const AGENTS_PAGE = 'agentes'
const PRIMARY_BUTTON_CLASSES =
  'cursor-pointer rounded-md bg-ink px-3 py-1.5 text-small font-medium text-bg shadow-paper transition-[transform,opacity] duration-150 ease-out hover:opacity-90 active:translate-x-px active:translate-y-px active:shadow-none motion-reduce:transition-none'
const SECONDARY_BUTTON_CLASSES =
  'cursor-pointer rounded-md border border-line bg-paper px-3 py-1.5 text-small text-ink transition-colors duration-150 hover:bg-surface-2 motion-reduce:transition-none'

const { t } = useI18n()
const roster = useRoster()
const navigation = useNavigation()
const modalOpen = ref(false)
const agentId = computed(() => invalidModelAgentId(props.message))
const title = computed(() =>
  agentId.value ? t('team.message.invalidModelFor', { name: roster.nameOf(agentId.value) }) : t('invalidModel.bannerTitle'),
)
</script>

<template>
  <div class="flex flex-col gap-2.5 rounded-md border border-warn/40 bg-surface p-3.5 text-caption text-ink shadow-paper" data-testid="invalid-model-decision">
    <div class="flex flex-wrap items-center gap-2">
      <span class="rounded-sm bg-warn-soft px-1.5 py-0.5 text-tiny font-semibold text-warn-text">{{ t('invalidModel.decisionBadge') }}</span>
      <p class="font-semibold text-ink">{{ title }}</p>
    </div>
    <p class="text-caption text-muted">{{ t('invalidModel.decisionHint') }}</p>
    <details class="text-tiny text-muted">
      <summary class="cursor-pointer select-none hover:text-ink">{{ t('team.message.viewTechnicalDetail') }}</summary>
      <p class="mt-1 whitespace-pre-wrap font-mono opacity-85">{{ message }}</p>
    </details>
    <div class="flex flex-wrap gap-2">
      <button type="button" :class="PRIMARY_BUTTON_CLASSES" @click="modalOpen = true">{{ t('invalidModel.fixAndOpenAgent') }}</button>
      <button type="button" :class="SECONDARY_BUTTON_CLASSES" @click="navigation.goTo(AGENTS_PAGE)">{{ t('invalidModel.openAgentPage') }}</button>
    </div>
    <InvalidModelModal :open="modalOpen" :error-message="message" :agent-id="agentId" @close="modalOpen = false" />
  </div>
</template>
