<script setup lang="ts">
import { Check, GitBranch } from 'lucide-vue-next'
import UiIcon from '../../ui/UiIcon.vue'
import { POPOVER_ROW_CLASSES } from '../sidebar/sidebarClasses'
import { useProjectPages } from './useProjectPages'

const emit = defineEmits<{ switched: [] }>()
const pages = useProjectPages()

async function pickBranch(name: string): Promise<void> {
  if (await pages.git.switchBranch(name)) emit('switched')
}
</script>

<template>
  <button
    v-for="name in pages.git.branches"
    :key="name"
    type="button"
    role="menuitem"
    data-testid="project-pages-branch"
    :class="[POPOVER_ROW_CLASSES, 'disabled:cursor-not-allowed disabled:opacity-50']"
    :disabled="pages.git.switching"
    :aria-current="pages.git.branch === name ? 'true' : undefined"
    @click="pickBranch(name)"
  >
    <UiIcon :icon="GitBranch" :size="14" class="shrink-0 text-muted" />
    <span class="min-w-0 flex-1 truncate" :title="name">{{ name }}</span>
    <Check v-if="pages.git.branch === name" class="size-3.5 shrink-0 text-accent" />
  </button>
  <p v-if="pages.git.error" role="alert" class="wrap-break-word px-2 py-1.5 text-tiny text-danger">{{ pages.git.error }}</p>
</template>
