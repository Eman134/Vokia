// Imita uma CLI de agente redesenhando a tela: muitas escritas pequenas por segundo, até ser encerrada.
const WRITES_PER_TICK = 4
const TICK_MS = 10
let line = 0
setInterval(() => {
  for (let index = 0; index < WRITES_PER_TICK; index += 1) {
    line += 1
    process.stdout.write(`\x1b[3${line % 8}m${String(line).padStart(8, '0')}\x1b[0m trabalhando em src/arquivo-${line % 97}.ts ${'·'.repeat(line % 40)}\r\n`)
  }
}, TICK_MS)
