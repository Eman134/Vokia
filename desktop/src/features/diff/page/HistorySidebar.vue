<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import CommitTreePanel from '../CommitTreePanel.vue'
import { DIFF_STATUS_BADGE, IDLE_ROW_CLASSES, SELECTED_ROW_CLASSES } from './diffStyle'
import type { CommitHistory } from './useCommitHistory'
import { useFileListArrowKeys } from './useFileListArrowKeys'

const props = defineProps<{ history: CommitHistory }>()
const { t } = useI18n()
const history = props.history
const filesRoot = ref<HTMLElement>()
const filePaths = computed(() => history.files.value.map((file) => file.path))
const { onKeydown } = useFileListArrowKeys(filesRoot, () => filePaths.value, () => history.selectedFile.value, history.selectFile)
</script>

<template>
  <CommitTreePanel :commits="history.commits.value" :selected-sha="history.selectedSha.value" :loading="history.loading.value" @select="(sha) => history.selectCommit(sha)" />
  <div v-if="history.files.value.length > 0" class="flex max-h-40 flex-col border-t border-line bg-surface-2/40">
    <div class="border-b border-line px-3 py-1.5 text-tiny font-medium text-muted">{{ t('diffPage.commitFilesHeading', { count: history.files.value.length }) }}</div>
    <div ref="filesRoot" class="overflow-y-auto p-1" @keydown="onKeydown">
      <button
        v-for="file in history.files.value"
        :key="file.path"
        type="button"
        data-file-row
        :class="['flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1 text-left text-tiny', file.path === history.selectedFile.value ? SELECTED_ROW_CLASSES : IDLE_ROW_CLASSES]"
        @click="history.selectFile(file.path)"
      >
        <span class="font-mono font-semibold">{{ DIFF_STATUS_BADGE[file.status].code }}</span>
        <span class="min-w-0 flex-1 truncate font-mono">{{ file.path }}</span>
      </button>
    </div>
  </div>
</template>
