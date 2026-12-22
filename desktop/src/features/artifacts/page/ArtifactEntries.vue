<script setup lang="ts">
import { planArtifactId } from '../artifactApi'
import ArtifactCard from '../ArtifactCard.vue'
import ArtifactListRow from '../ArtifactListRow.vue'
import type { ArtifactsLayout } from '../artifactsView'
import PlanCard from '../PlanCard.vue'
import { useArtifacts } from '../useArtifacts'
import type { CatalogEntry } from './catalogEntry'
import { useEntryPresentation } from './useEntryPresentation'

const GRID_CLASSES = 'relative grid grid-cols-[repeat(auto-fill,minmax(min(210px,100%),1fr))] gap-2.5 p-0.5'
const LIST_CLASSES = 'relative flex flex-col rounded-md border border-line bg-surface'

defineProps<{ entries: readonly CatalogEntry[]; layout: ArtifactsLayout }>()
const emit = defineEmits<{ open: [entry: CatalogEntry]; menu: [event: MouseEvent, entry: CatalogEntry] }>()

const artifacts = useArtifacts()
const { kindLabelOf, kindOf, chipOf, progressOf } = useEntryPresentation()
</script>

<template>
  <div v-if="layout === 'lista'" :class="LIST_CLASSES">
    <ArtifactListRow
      v-for="entry in entries"
      :id="entry.id"
      :key="entry.key"
      :title="entry.title"
      :kind-label="kindOf(entry)"
      :chip="chipOf(entry)"
      :progress="progressOf(entry)"
      :updated-at="entry.updatedAt"
      @open="emit('open', entry)"
      @contextmenu.prevent="emit('menu', $event, entry)"
    />
  </div>
  <div v-else :class="GRID_CLASSES">
    <template v-for="entry in entries" :key="entry.key">
      <PlanCard
        v-if="entry.plan"
        :item="entry.plan.item"
        :proposal="entry.plan.proposal"
        :state="entry.plan.state"
        :stages="entry.plan.stages"
        :criteria-progress="artifacts.progress[planArtifactId(entry.plan.item.id)]"
        @open="emit('open', entry)"
        @contextmenu.prevent="emit('menu', $event, entry)"
      />
      <ArtifactCard
        v-else-if="entry.document"
        :summary="entry.document"
        :kind-label="kindLabelOf(entry.document.kind)"
        :progress="artifacts.progress[entry.document.id]"
        @open="emit('open', entry)"
        @contextmenu.prevent="emit('menu', $event, entry)"
      />
    </template>
  </div>
</template>
