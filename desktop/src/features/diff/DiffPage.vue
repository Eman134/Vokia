<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiButton from '../../ui/UiButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiNotice from '../../ui/UiNotice.vue'
import VokiaMascot from '../brand/VokiaMascot.vue'
import { useProjects } from '../projects/useProjects'
import type { DiffTarget } from '../sidePanel/useSidePanel'
import DiffLinesPane from './page/DiffLinesPane.vue'
import DiffScopeControls from './page/DiffScopeControls.vue'
import DiffSidebar from './page/DiffSidebar.vue'
import { useDiffPage } from './page/useDiffPage'

const props = defineProps<{ embedded?: boolean; target?: DiffTarget | null }>()

const { t } = useI18n()
const navigation = useNavigation()
const projects = useProjects()
const page = useDiffPage(props.embedded ? () => props.target ?? null : undefined)
const { error, changes } = page
</script>

<template>
  <div :class="`flex min-w-0 flex-1 flex-col gap-3 overflow-hidden ${PAGE_INSET_CLASSES}`">
    <div
      v-if="projects.selected && changes.isGitRepo.value"
      class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-line/70 pb-2.5"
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
    <div v-else class="flex min-h-0 flex-1 flex-col gap-2.5">
      <UiNotice v-if="error" :text="error" @close="error = null" />
      <div class="grid min-h-0 flex-1 grid-cols-1 grid-rows-[auto_minmax(0,1fr)] gap-3 @3xl/page:grid-cols-[276px_minmax(0,1fr)] @3xl/page:grid-rows-1 @5xl/page:grid-cols-[300px_minmax(0,1fr)]">
        <DiffSidebar :page="page" />
        <DiffLinesPane :page="page" />
      </div>
    </div>
  </div>
</template>
