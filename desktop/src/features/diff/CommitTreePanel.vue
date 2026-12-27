<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { GitCommitNode } from '../workspaceTree/workspaceTreeApi'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

const props = defineProps<{
  commits: GitCommitNode[]
  selectedSha: string | null
  loading?: boolean
}>()

const emit = defineEmits<{
  select: [sha: string]
}>()

const { t } = useI18n()

const LANE_COLORS = [
  'var(--color-accent)',
  'var(--color-project-cyan)',
  'var(--color-project-emerald)',
  'var(--color-project-amber)',
  'var(--color-project-purple)',
  'var(--color-project-pink)',
]
const ROW_H = 52
const LANE_W = 14
const PAD_X = 10

interface GraphRow {
  commit: GitCommitNode
  lane: number
  color: string
  links: Array<{ x1: number; y1: number; x2: number; y2: number; color: string }>
}

const graph = computed(() => {
  const activeLanes: Array<string | null> = []
  const rows: GraphRow[] = []

  const allocLane = (sha: string, preferred?: number): number => {
    if (preferred !== undefined && activeLanes[preferred] === null) {
      activeLanes[preferred] = sha
      return preferred
    }
    const emptyIdx = activeLanes.indexOf(null)
    if (emptyIdx !== -1) {
      activeLanes[emptyIdx] = sha
      return emptyIdx
    }
    activeLanes.push(sha)
    return activeLanes.length - 1
  }

  for (let rowIdx = 0; rowIdx < props.commits.length; rowIdx += 1) {
    const commit = props.commits[rowIdx]
    let lane = activeLanes.indexOf(commit.sha)
    if (lane === -1) {
      lane = allocLane(commit.sha)
    }
    // Clear any duplicate lanes pointing to this sha
    for (let i = 0; i < activeLanes.length; i += 1) {
      if (i !== lane && activeLanes[i] === commit.sha) {
        activeLanes[i] = null
      }
    }

    const color = LANE_COLORS[lane % LANE_COLORS.length]
    const links: GraphRow['links'] = []

    // Continue lines for other active lanes passing through this row
    for (let i = 0; i < activeLanes.length; i += 1) {
      if (i !== lane && activeLanes[i] !== null) {
        const x = PAD_X + i * LANE_W
        links.push({
          x1: x,
          y1: 0,
          x2: x,
          y2: ROW_H,
          color: LANE_COLORS[i % LANE_COLORS.length],
        })
      }
    }

    const xSelf = PAD_X + lane * LANE_W
    if (rowIdx > 0) {
      links.push({
        x1: xSelf,
        y1: 0,
        x2: xSelf,
        y2: ROW_H / 2,
        color,
      })
    }

    // Assign parents to lanes
    activeLanes[lane] = null
    commit.parents.forEach((parentSha, pIdx) => {
      let targetLane = activeLanes.indexOf(parentSha)
      if (targetLane === -1) {
        targetLane = allocLane(parentSha, pIdx === 0 ? lane : undefined)
      }
      const xTarget = PAD_X + targetLane * LANE_W
      links.push({
        x1: xSelf,
        y1: ROW_H / 2,
        x2: xTarget,
        y2: ROW_H,
        color: pIdx === 0 ? color : LANE_COLORS[targetLane % LANE_COLORS.length],
      })
    })

    rows.push({ commit, lane, color, links })
  }

  const maxLane = Math.max(0, ...rows.map((r) => r.lane), activeLanes.length - 1)
  return {
    rows,
    svgWidth: Math.max(32, PAD_X * 2 + maxLane * LANE_W),
  }
})

function formatRelativeTime(tsSeconds: number): string {
  if (!tsSeconds) return ''
  const diffSec = Math.max(0, Math.floor(Date.now() / 1000) - tsSeconds)
  if (diffSec < 60) return `${diffSec}s`
  const diffMin = Math.floor(diffSec / 60)
  if (diffMin < 60) return `${diffMin}m`
  const diffHours = Math.floor(diffMin / 60)
  if (diffHours < 24) return `${diffHours}h`
  const diffDays = Math.floor(diffHours / 24)
  return `${diffDays}d`
}
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col overflow-y-auto" data-testid="commit-tree-panel">
    <div v-if="loading && commits.length === 0" class="p-3 text-small text-muted">
      {{ t('diffPage.loadingHistory') }}
    </div>
    <div v-else-if="commits.length === 0" class="p-3 text-small text-muted">
      {{ t('diffPage.noCommits') }}
    </div>
    <button
      v-for="row in graph.rows"
      :key="row.commit.sha"
      type="button"
      :class="[
        'flex w-full cursor-pointer items-stretch border-b border-line/50 text-left transition-colors',
        INK_FOCUS_CLASSES,
        row.commit.sha === selectedSha ? 'bg-accent-soft/80' : 'hover:bg-hover',
      ]"
      :style="{ height: `${ROW_H}px` }"
      @click="emit('select', row.commit.sha)"
    >
      <svg
        :width="graph.svgWidth"
        :height="ROW_H"
        class="shrink-0"
        aria-hidden="true"
      >
        <path
          v-for="(link, idx) in row.links"
          :key="idx"
          :d="
            link.x1 === link.x2
              ? `M ${link.x1} ${link.y1} L ${link.x2} ${link.y2}`
              : `M ${link.x1} ${link.y1} C ${link.x1} ${(link.y1 + link.y2) / 2}, ${link.x2} ${(link.y1 + link.y2) / 2}, ${link.x2} ${link.y2}`
          "
          fill="none"
          :stroke="link.color"
          stroke-width="1.8"
          stroke-opacity="0.85"
        />
        <circle
          :cx="PAD_X + row.lane * LANE_W"
          :cy="ROW_H / 2"
          r="4"
          :fill="row.commit.sha === selectedSha ? row.color : 'var(--color-surface)'"
          :stroke="row.color"
          stroke-width="2"
        />
      </svg>

      <div class="flex min-w-0 flex-1 flex-col justify-center gap-0.5 py-1 pr-2.5">
        <div class="flex items-center gap-1.5">
          <span class="min-w-0 flex-1 truncate text-small font-medium text-ink">
            {{ row.commit.summary }}
          </span>
        </div>
        <div class="flex flex-wrap items-center gap-1.5 text-tiny text-faint">
          <span class="font-mono">{{ row.commit.shortSha }}</span>
          <span>·</span>
          <span class="truncate max-w-24">{{ row.commit.author }}</span>
          <span v-if="row.commit.timestamp">· {{ formatRelativeTime(row.commit.timestamp) }}</span>
          <span
            v-for="refLabel in row.commit.refs.slice(0, 2)"
            :key="refLabel"
            class="rounded-sm bg-surface-2 px-1 py-0.25 font-mono text-tiny text-accent"
          >
            {{ refLabel }}
          </span>
        </div>
      </div>
    </button>
  </div>
</template>
