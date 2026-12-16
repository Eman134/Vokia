<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import { useArtifacts } from '../../artifacts/useArtifacts'
import LinkedPageSubpanel from './LinkedPageSubpanel.vue'
import type { SubpanelProps } from './subpanelTypes'

defineProps<SubpanelProps>()
const { t } = useI18n()
const artifacts = useArtifacts()
const navigation = useNavigation()
const items = computed(() => artifacts.documents.map((doc) => ({ id: doc.id, title: doc.title, detail: doc.kind })))
</script>

<template>
  <LinkedPageSubpanel
    :summary="t('agents.subpanel.artifactsSummary', { count: artifacts.documents.length })"
    :items="items"
    :action-label="t('agents.subpanel.openArtifacts')"
    @open="navigation.goTo('canvas')"
  />
</template>
