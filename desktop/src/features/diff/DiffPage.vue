<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { PAGE_LABELS } from '../../shell/railNav'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import { useProjects } from '../projects/useProjects'
import DiffLinesPane from './page/DiffLinesPane.vue'
import DiffScopeControls from './page/DiffScopeControls.vue'
import DiffSidebar from './page/DiffSidebar.vue'
import { useDiffPage } from './page/useDiffPage'

const { t } = useI18n()
const projects = useProjects()
const page = useDiffPage()
const { error, changes } = page
</script>

<template>
  <div :class="`flex min-w-0 flex-1 flex-col overflow-hidden ${PAGE_INSET_CLASSES}`">
    <UiPageHeader :title="PAGE_LABELS.diff">
      <template #actions>
        <DiffScopeControls v-if="projects.selected" :page="page" />
      </template>
    </UiPageHeader>

    <div v-if="!projects.selected" class="flex flex-1 items-center justify-center">
      <UiEmpty :title="t('diffPage.noProject')" />
    </div>
    <div v-else-if="!changes.isGitRepo.value" class="flex flex-1 items-center justify-center">
      <UiEmpty :title="t('diffPage.notGitRepo')" />
    </div>
    <div v-else class="flex min-h-0 flex-1 flex-col gap-3">
      <div v-if="error" role="alert" class="flex items-center justify-between gap-2 rounded-md border border-danger/40 bg-danger/10 px-3 py-2 text-caption text-danger">
        <span class="min-w-0 wrap-break-word">{{ error }}</span>
        <button type="button" class="shrink-0 cursor-pointer text-tiny font-medium hover:underline" @click="error = null">×</button>
      </div>
      <div class="grid min-h-0 flex-1 grid-cols-1 grid-rows-[auto_minmax(0,1fr)] gap-4 @3xl/page:grid-cols-[290px_minmax(0,1fr)] @3xl/page:grid-rows-1 @5xl/page:grid-cols-[320px_minmax(0,1fr)]">
        <DiffSidebar :page="page" />
        <DiffLinesPane :page="page" />
      </div>
    </div>
  </div>
</template>
