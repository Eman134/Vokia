<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import { useProjects } from '../projects/useProjects'
import AgentList from './AgentList.vue'
import Conversation from './Conversation.vue'

const PAGE_CLASSES = 'flex min-w-0 flex-1 flex-col gap-1.5 overflow-hidden px-4 pt-2 pb-16 md:gap-2.5 md:px-8 md:pt-3 md:pb-18'
const PANELS_CLASSES = `flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto ${HIDDEN_SCROLLBAR_CLASSES} md:flex-row md:gap-3.5 md:overflow-hidden`

const { t } = useI18n()
const projectsStore = useProjects()
const projectName = computed(() => projectsStore.selected?.name ?? '')
</script>

<template>
  <main :class="PAGE_CLASSES">
    <UiPageHeader :title="t('team.pageTitle')" :project-name="projectName" />
    <div :class="PANELS_CLASSES">
      <AgentList />
      <Conversation />
    </div>
  </main>
</template>
