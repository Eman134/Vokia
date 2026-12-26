<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import UiButton from '../../ui/UiButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiNotice from '../../ui/UiNotice.vue'
import VokiaMascot from '../brand/VokiaMascot.vue'
import { useProjects } from '../projects/useProjects'
import DiffLinesPane from './page/DiffLinesPane.vue'
import DiffScopeControls from './page/DiffScopeControls.vue'
import { usePanelDiff } from './page/usePanelDiff'

const { t } = useI18n()
const navigation = useNavigation()
const projects = useProjects()
const { page } = usePanelDiff()
const { error, changes } = page
</script>

<template>
  <div class="flex min-w-0 flex-1 flex-col overflow-hidden">
    <div
      v-if="projects.selected && changes.isGitRepo.value"
      class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-line bg-surface px-3 py-2"
    >
      <DiffScopeControls :page="page" />
    </div>

    <div v-if="!projects.selected" class="flex flex-1 items-center justify-center">
      <UiEmpty :title="t('diffPage.noProject')" :text="t('diffPage.noProjectText')">
        <template #mascot>
          <VokiaMascot look="tudo-em-dia" />
        </template>
        <template #action>
          <UiButton variant="primary" size="sm" @press="navigation.goTo('novo-projeto')">{{ t('diffPage.newProject') }}</UiButton>
        </template>
      </UiEmpty>
    </div>
    <div v-else-if="!changes.isGitRepo.value" class="flex flex-1 items-center justify-center">
      <UiEmpty :title="t('diffPage.notGitRepo')" :text="t('diffPage.notGitRepoText')">
        <template #mascot>
          <VokiaMascot look="tudo-em-dia" />
        </template>
        <template #action>
          <div class="flex items-center gap-2">
            <UiButton variant="quiet" size="sm" @press="navigation.goTo('backlog')">{{ t('diffPage.goToTasks') }}</UiButton>
            <UiButton variant="quiet" size="sm" @press="navigation.openConversation()">{{ t('diffPage.goToWork') }}</UiButton>
          </div>
        </template>
      </UiEmpty>
    </div>
    <div v-else class="flex min-h-0 flex-1 flex-col">
      <div v-if="error" class="px-3 pt-2">
        <UiNotice :text="error" @close="error = null" />
      </div>
      <DiffLinesPane :page="page" flush class="flex-1" />
    </div>
  </div>
</template>
