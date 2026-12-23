// Apoio dos E2E em fases (pre/run/post com o app fechado entre elas): checks, diretório de dados, ACL, leitura do banco e relatório.
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { appendFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { DatabaseSync } from 'node:sqlite'
import { join } from 'node:path'

export const DB_FILE = 'vokia.db'
export const sameJson = (left, right) => JSON.stringify(left) === JSON.stringify(right)
export const sha256 = (path) => createHash('sha256').update(readFileSync(path)).digest('hex')

export function createKit({ identifier, dataDir, outDir, phase, resultPath, title, scriptName, runCommand, checksName = 'checks.jsonl' }) {
  const dbPath = join(dataDir ?? '', DB_FILE)
  const checksPath = join(outDir, checksName)

  function check(name, passed, detail = '') {
    const row = { phase, name, passed: Boolean(passed), detail }
    mkdirSync(outDir, { recursive: true })
    appendFileSync(checksPath, `${JSON.stringify(row)}\n`)
    console.log(`${row.passed ? 'OK    ' : 'FALHOU'} [${phase}] ${name}${row.passed ? '' : ` :: ${JSON.stringify(detail)}`}`)
  }

  // Só mexe em diretório de dados do identificador de teste: nunca no do app do usuário.
  function resetDataDir() {
    const expected = identifier
    if (!dataDir || !dataDir.endsWith(expected)) {
      throw new Error(`PERSIST_DATA_DIR inválido (precisa terminar em ${expected}): ${dataDir}`)
    }
    rmSync(dataDir, { recursive: true, force: true })
    mkdirSync(dataDir, { recursive: true })
  }

  // Pelo SID: "USERNAME" ou o nome de conta resolvem para outro principal no icacls e a negação não pega.
  function userSid() {
    const output = spawnSync(join(process.env.SystemRoot, 'System32', 'whoami.exe'), ['/user', '/fo', 'csv', '/nh'], { encoding: 'utf8' }).stdout
    return `*${output.trim().split(',')[1].replaceAll('"', '')}`
  }

  function denyDirWrite() {
    const denied = spawnSync('icacls', [dataDir, '/deny', `${userSid()}:(WD,AD)`], { encoding: 'utf8' })
    if (denied.status !== 0) throw new Error(`icacls falhou: ${denied.stdout}${denied.stderr}`)
  }

  function restoreDirAcl() {
    spawnSync('icacls', [dataDir, '/remove:d', userSid()], { encoding: 'utf8' })
    spawnSync('attrib', ['-R', dbPath], { encoding: 'utf8' })
  }

  function readDb(sql) {
    const db = new DatabaseSync(dbPath, { readOnly: true })
    try {
      return db.prepare(sql).all().map((row) => ({ ...row }))
    } finally {
      db.close()
    }
  }

  function report() {
    const rows = readFileSync(checksPath, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line))
    const failed = rows.filter((row) => !row.passed)
    const phases = [...new Set(rows.map((row) => row.phase))]
    const lines = [
      `# Resultado · ${title}`,
      '',
      `**Veredito do script:** ${failed.length === 0 ? 'PASSOU' : 'FALHOU'} · ${rows.length - failed.length} de ${rows.length} checks.`,
      '',
      `Gerado por \`desktop/e2e/${scriptName} report\`. Repetível: \`${runCommand}\` (identificador \`${identifier}\`, CLI falso \`e2e/fake-claude\`).`,
      '',
    ]
    for (const name of phases) {
      lines.push(`## Fase ${name}`, '', '| Check | Resultado |', '|---|---|')
      for (const row of rows.filter((item) => item.phase === name)) {
        const detail = row.passed ? '' : ` · \`${JSON.stringify(row.detail).slice(0, 300).replaceAll('|', '/')}\``
        lines.push(`| ${row.name.replaceAll('|', '/')} | ${row.passed ? 'PASSOU' : 'FALHOU'}${detail} |`)
      }
      lines.push('')
    }
    const extra = join(outDir, 'notas-finais.md')
    if (existsSync(extra)) lines.push(readFileSync(extra, 'utf8'))
    writeFileSync(resultPath, `${lines.join('\n')}\n`)
    console.log(`${failed.length === 0 ? 'PASSOU' : 'FALHOU'}: ${rows.length - failed.length}/${rows.length}`)
    process.exitCode = failed.length === 0 ? 0 : 1
  }

  return { dbPath, check, resetDataDir, denyDirWrite, restoreDirAcl, readDb, report }
}
