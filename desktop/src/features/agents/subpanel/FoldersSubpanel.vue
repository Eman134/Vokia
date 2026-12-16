<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiField from '../../../ui/UiField.vue'
import { ROW_BUTTON_CLASSES, ROW_CLASSES, type AgentPatch, type SubpanelProps } from './subpanelTypes'

// Nome da flag do CLI que libera pastas extras: é o mesmo em qualquer idioma.
const ADD_DIR_FLAG = '--add-dir'

const props = defineProps<SubpanelProps>()
const emit = defineEmits<{ patch: [changes: AgentPatch] }>()
const { t } = useI18n()
const newDir = ref('')
const dirs = computed(() => props.agent.extraDirs ?? [])

function add(): void {
  const dir = newDir.value.trim()
  if (!dir) return
  if (!dirs.value.includes(dir)) emit('patch', { extraDirs: [...dirs.value, dir] })
  newDir.value = ''
}

function remove(index: number): void {
  emit('patch', { extraDirs: dirs.value.filter((_, position) => position !== index) })
}
</script>

<template>
  <div class="flex flex-col gap-3">
    <p class="text-caption text-muted">{{ t('agents.subpanel.foldersHint', { flag: ADD_DIR_FLAG }) }}</p>
    <ul v-if="dirs.length > 0" class="flex flex-col gap-1.5">
      <li v-for="(dir, index) in dirs" :key="`${dir}-${index}`" :class="ROW_CLASSES">
        <span class="truncate font-mono text-ink">{{ dir }}</span>
        <button
          type="button"
          :class="[ROW_BUTTON_CLASSES, INK_FOCUS_CLASSES, 'text-danger']"
          :disabled="saving || agent.builtin"
          :aria-label="t('agents.subpanel.removeFolder')"
          @click="remove(index)"
        >
          &times;
        </button>
      </li>
    </ul>
    <p v-else class="text-caption text-muted">{{ t('agents.subpanel.noExtraFolders') }}</p>
    <div v-if="!agent.builtin" class="flex items-end gap-2">
      <UiField
        v-model="newDir"
        class="min-w-0 flex-1"
        :label="t('agents.subpanel.addDirectory')"
        :placeholder="t('agents.subpanel.addDirectoryPlaceholder')"
        @keydown.enter.prevent="add"
      />
      <UiButton variant="quiet" size="sm" :disabled="saving || !newDir.trim()" @press="add">{{ t('common.add') }}</UiButton>
    </div>
  </div>
</template>
