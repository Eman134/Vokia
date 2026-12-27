<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { projectInstructionsStatus, type ProjectInstructionsStatus } from './projectsApi'

const props = defineProps<{ projectId: number }>()
const { t } = useI18n()

const cut = ref<ProjectInstructionsStatus[]>([])

watch(
  () => props.projectId,
  async (projectId) => {
    cut.value = []
    try {
      const files = await projectInstructionsStatus(projectId)
      if (projectId === props.projectId) cut.value = files.filter((file) => file.truncated)
    } catch (cause) {
      console.error(cause)
    }
  },
  { immediate: true },
)
</script>

<template>
  <div
    v-for="file in cut"
    :key="file.file"
    class="flex flex-col gap-0.5 border-l-2 border-graphite py-1.5 pl-3 pr-2 text-caption text-ink"
    data-testid="project-instructions-cut"
  >
    <p>{{ t('projects.instructions.cut', { file: file.file, chars: file.chars, limit: file.limit }) }}</p>
    <p v-if="file.omittedSections.length > 0" class="text-tiny text-muted">
      {{ t('projects.instructions.omitted', { sections: file.omittedSections.join('; ') }) }}
    </p>
  </div>
</template>
