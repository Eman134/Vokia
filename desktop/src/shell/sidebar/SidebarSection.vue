<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { ChevronDown, ChevronRight } from 'lucide-vue-next'
import { projectColorCss, projectColorOf } from '../../features/projects/projectColors'
import ProjectIcon from '../../features/projects/ProjectIcon.vue'
import { STATUS_LOOKS } from '../../features/workHub/sidebar/threadStatuses'
import { useSidebarScope } from '../../features/workHub/sidebar/useSidebarScope'
import { useSidebarThreads, type SidebarSection } from '../../features/workHub/sidebar/useSidebarThreads'
import UiIcon from '../../ui/UiIcon.vue'
import { ROW_CLASSES, SEE_MORE_CLASSES } from './sidebarClasses'
import SidebarThreadRow, { type EntryMenuRequest } from './SidebarThreadRow.vue'

const props = defineProps<{ section: SidebarSection; now: number; openMenuKey: string | null }>()
const emit = defineEmits<{ menu: [request: EntryMenuRequest] }>()

const { t } = useI18n()
const scope = useSidebarScope()
const threads = useSidebarThreads()
const expanded = computed(() => Boolean(scope.expandedSections[props.section.id]))
const lineColor = computed(() =>
  props.section.project ? projectColorCss(projectColorOf(props.section.project)) : 'var(--color-graphite-soft)',
)
const name = computed(() => props.section.project?.name ?? t('workHub.noProject'))
</script>

<template>
  <section class="relative mt-3.5 pt-2.5" :data-testid="`sidebar-section-${section.id}`">
    <span class="absolute inset-x-2 top-0 h-0.5 rounded-full opacity-80" :style="{ background: lineColor }" aria-hidden="true" />
    <component
      :is="section.collapsible ? 'button' : 'div'"
      :type="section.collapsible ? 'button' : undefined"
      :class="[ROW_CLASSES, 'font-semibold text-ink', section.collapsible ? 'pl-1.5 hover:bg-hover' : 'cursor-default!']"
      :aria-expanded="section.collapsible ? section.open : undefined"
      @click="section.collapsible && scope.setOpen(section.id, !section.open)"
    >
      <UiIcon v-if="section.collapsible" :icon="section.open ? ChevronDown : ChevronRight" :size="12" class="shrink-0 text-muted" />
      <ProjectIcon v-if="section.project" :icon="section.project.symbol" :color="projectColorOf(section.project)" class="size-3.5 shrink-0" />
      <UiIcon v-else :path="STATUS_LOOKS.chat.path" :size="13" class="shrink-0 text-muted" />
      <span class="min-w-0 flex-1 truncate">{{ name }}</span>
      <span v-if="!section.open" class="shrink-0 text-tiny font-normal text-muted">{{ section.total }}</span>
    </component>
    <template v-if="section.open">
      <SidebarThreadRow
        v-for="entry in section.visible"
        :key="entry.key"
        :entry="entry"
        :now="now"
        :menu-open="openMenuKey === entry.key"
        @open="threads.open(entry)"
        @menu="emit('menu', $event)"
      />
      <button v-if="section.hiddenCount > 0 || expanded" type="button" :class="SEE_MORE_CLASSES" @click="scope.toggleExpanded(section.id)">
        {{ expanded ? t('sidebar.showLess') : t('sidebar.seeMore', { count: section.hiddenCount }) }}
      </button>
      <p v-if="section.total === 0" class="px-2 py-1 text-caption text-muted">{{ t('sidebar.empty') }}</p>
    </template>
  </section>
</template>
