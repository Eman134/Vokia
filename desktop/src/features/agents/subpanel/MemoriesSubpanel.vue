<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import { useLearningSuggestions } from '../../memory/useLearningSuggestions'
import LinkedPageSubpanel from './LinkedPageSubpanel.vue'
import type { SubpanelProps } from './subpanelTypes'

defineProps<SubpanelProps>()
const { t } = useI18n()
const learning = useLearningSuggestions()
const navigation = useNavigation()
const items = computed(() => learning.memories.map((memory) => ({ id: memory.id, title: memory.fact, detail: memory.source })))
</script>

<template>
  <LinkedPageSubpanel
    :summary="t('agents.subpanel.memoriesSummary', { memories: learning.memories.length, pending: learning.pendingMemoryCount })"
    :items="items"
    stacked
    :action-label="t('agents.subpanel.openMemory')"
    @open="navigation.goTo('memoria')"
  />
</template>
