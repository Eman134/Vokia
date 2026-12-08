#!/usr/bin/env node
// Executor consolidado da suíte E2E do Vokia.
// Uso:
//   node e2e/run.mjs --list
//   node e2e/run.mjs --group smoke|fluxo|visual|all [--dry-run]
import fs from 'node:fs'
import path from 'node:path'
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const E2E_DIR = path.dirname(fileURLToPath(import.meta.url))

function classifyScript(filename) {
  const lower = filename.toLowerCase()
  if (/(visual|tema|avatar|balao|layout|captura|tela|onboarding|mapa|icone)/.test(lower)) {
    return 'visual'
  }
  if (/(fluxo|orquestr|deleg|decisao|backlog|card|plano|sprint|worktree|handoff|fila|canal|thread)/.test(lower)) {
    return 'fluxo'
  }
  return 'smoke'
}

function discoverScripts() {
  const entries = fs.readdirSync(E2E_DIR, { withFileTypes: true })
  return entries
    .filter((entry) => entry.isFile() && entry.name.endsWith('.cdp.mjs'))
    .map((entry) => ({
      name: entry.name,
      file: path.join(E2E_DIR, entry.name),
      group: classifyScript(entry.name),
    }))
    .sort((a, b) => a.name.localeCompare(b.name))
}

function parseArgs(argv) {
  let group = 'smoke'
  let listOnly = false
  let dryRun = false
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]
    if (arg === '--list') listOnly = true
    else if (arg === '--dry-run') dryRun = true
    else if (arg === '--group' && argv[i + 1]) {
      group = argv[++i]
    }
  }
  return { group, listOnly, dryRun }
}

const { group, listOnly, dryRun } = parseArgs(process.argv.slice(2))
const validGroups = new Set(['smoke', 'fluxo', 'visual', 'all'])
if (!validGroups.has(group)) {
  console.error(`Grupo inválido: "${group}". Use: smoke | fluxo | visual | all`)
  process.exit(2)
}

const all = discoverScripts()
const selected = group === 'all' ? all : all.filter((item) => item.group === group)

if (listOnly) {
  const counts = { smoke: 0, fluxo: 0, visual: 0 }
  for (const item of all) counts[item.group]++
  console.log(`Total de scripts CDP: ${all.length} (smoke: ${counts.smoke}, fluxo: ${counts.fluxo}, visual: ${counts.visual})`)
  for (const item of selected) {
    console.log(`  [${item.group}] ${item.name}`)
  }
  process.exit(0)
}

if (selected.length === 0) {
  console.log(`Nenhum script encontrado para o grupo "${group}".`)
  process.exit(0)
}

let passed = 0
let failed = 0
for (const item of selected) {
  if (dryRun) {
    console.log(`[dry-run] node ${path.relative(process.cwd(), item.file)}`)
    passed++
    continue
  }
  console.log(`\n=== [${item.group}] ${item.name} ===`)
  const res = spawnSync(process.execPath, [item.file], {
    cwd: path.resolve(E2E_DIR, '..'),
    stdio: 'inherit',
  })
  if (res.status === 0) passed++
  else failed++
}

console.log(`\nResumo E2E (${group}): ${passed} passaram, ${failed} falharam (total ${selected.length}).`)
process.exit(failed > 0 ? 1 : 0)
