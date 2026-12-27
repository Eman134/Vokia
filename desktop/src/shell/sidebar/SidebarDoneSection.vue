<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { ChevronDown, ChevronRight } from 'lucide-vue-next'
import { STATUS_LOOKS } from '../../features/workHub/sidebar/threadStatuses'
import { useSidebarScope } from '../../features/workHub/sidebar/useSidebarScope'
import { useSidebarThreads } from '../../features/workHub/sidebar/useSidebarThreads'
import UiIcon from '../../ui/UiIcon.vue'
import { ROW_CLASSES, ROW_LIST_CLASSES, SEE_MORE_CLASSES } from './sidebarClasses'
import SidebarThreadRow, { type EntryMenuRequest } from './SidebarThreadRow.vue'

defineProps<{ now: number; openMenuKey: string | null }>()
const emit = defineEmits<{ menu: [request: EntryMenuRequest] }>()

const { t } = useI18n()
const scope = useSidebarScope()
const threads = useSidebarThreads()
const section = computed(() => threads.done)
const expanded = computed(() => Boolean(scope.expandedSections[section.value.id]))
</script>

<template>
  <!-- Presa ao rodapé da lista: fica no fim quando há pouca coisa e continua à vista quando a lista rola. -->
  <section class="sticky bottom-0 -mx-2 mt-auto shrink-0 border-t border-line bg-paper px-2 pt-1 pb-1.5" data-testid="sidebar-done">
    <button
      type="button"
      :class="[ROW_CLASSES, 'pl-1.5 font-semibold text-ink hover:bg-hover']"
      :aria-expanded="section.open"
      @click="scope.setOpen(section.id, !section.open)"
    >
      <UiIcon :icon="section.open ? ChevronDown : ChevronRight" :size="12" class="shrink-0 text-muted" />
      <UiIcon :path="STATUS_LOOKS.done.path" :size="13" class="shrink-0" :class="STATUS_LOOKS.done.colorClass" />
      <span class="min-w-0 flex-1 truncate">{{ t('sidebar.doneSection') }}</span>
      <span class="shrink-0 text-tiny font-normal tabular-nums text-muted">{{ section.total }}</span>
    </button>
    <div v-if="section.open" :class="[ROW_LIST_CLASSES, 'max-h-[35vh] content-start overflow-y-auto']">
      <SidebarThreadRow
        v-for="entry in section.visible"
        :key="entry.key"
        :entry="entry"
        :now="now"
        :menu-open="openMenuKey === entry.key"
        :show-project-icon="scope.project === null"
        @open="threads.open(entry)"
        @menu="emit('menu', $event)"
      />
      <button v-if="section.hiddenCount > 0 || expanded" type="button" :class="SEE_MORE_CLASSES" @click="scope.toggleExpanded(section.id)">
        {{ expanded ? t('sidebar.showLess') : t('sidebar.seeMore', { count: section.hiddenCount }) }}
      </button>
      <p v-if="section.total === 0" class="px-2 py-1 text-caption text-muted">{{ t('sidebar.doneEmpty') }}</p>
    </div>
  </section>
</template>
