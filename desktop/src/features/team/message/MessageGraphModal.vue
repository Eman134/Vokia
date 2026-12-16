<script setup lang="ts">
import { computed, toRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { VokiaMessage } from '../events'
import ContextGraphModal from '../../memory/ContextGraphModal.vue'
import { useProjects } from '../../projects/useProjects'
import { graphQueryOf } from './messageGraph'
import { useMessageMeta } from './useMessageMeta'

const props = defineProps<{ message: VokiaMessage }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const projects = useProjects()
const meta = useMessageMeta(toRef(props, 'message'))
const summary = computed(() => {
  const { from, to, itemId } = props.message
  const parts = [`${meta.speakerName(from)} → ${meta.speakerName(to)}`, itemId, meta.usageModel.value, meta.usageCost.value]
  return parts.filter(Boolean).join(' · ')
})
</script>

<template>
  <ContextGraphModal
    open
    :project-id="message.projectId ?? projects.selected?.id"
    :title="t('team.message.graphTitle')"
    :query="graphQueryOf(message)"
    :context-text="message.text"
    :card-id="message.itemId"
    :agent="message.from !== 'user' ? message.from : undefined"
    :meta-summary="summary"
    @close="emit('close')"
  />
</template>
