<script setup lang="ts">
import type { ArtifactDocument } from '../artifactApi'
import ArtifactDropOverlay from './ArtifactDropOverlay.vue'
import ArtifactDropReview from './ArtifactDropReview.vue'
import { useArtifactDrop, type DropMode } from './useArtifactDrop'

const props = defineProps<{ mode: DropMode }>()
const emit = defineEmits<{ imported: [documents: ArtifactDocument[]] }>()

const { dragging, reviewing, triageable, isKnown, items, withTriage, instructions, importing, error, confirm, cancel } = useArtifactDrop({
  mode: () => props.mode,
  onImported: (documents) => emit('imported', documents),
})
</script>

<template>
  <ArtifactDropOverlay v-if="dragging" />
  <ArtifactDropReview
    v-if="reviewing"
    v-model:with-triage="withTriage"
    v-model:instructions="instructions"
    :items="items"
    :is-known="isKnown"
    :triageable="triageable"
    :importing="importing"
    :error="error"
    @confirm="confirm"
    @cancel="cancel"
  />
</template>
