# Suíte E2E · Vokia

Esta pasta reúne os scripts CDP (`*.cdp.mjs`), helpers, fixtures e fontes dos shims (`fake-claude/claude-shim.rs`, `fake-gh/gh-shim.rs`) usados para validar o app em execução real.

## O que é versionado vs ignorado

- **Versionado no Git:** scripts `*.cdp.mjs`, runners, fixtures, mocks e fontes `*-shim.rs`.
- **Ignorado em `desktop/.gitignore`:** pastas `evidencias-*/`, `.dist-*/`, relatórios `RESULTADO*.md`, logs (`*.log`, `*.out`) e binários compilados (`*.exe`, `*.pdb`).

## Execução consolidada

A partir de `desktop/`:

```powershell
# Listar grupos e scripts disponíveis
node e2e/run.mjs --list

# Executar um grupo específico (smoke | fluxo | visual | all)
node e2e/run.mjs --group smoke
node e2e/run.mjs --group fluxo
node e2e/run.mjs --group visual
```

## Compilando os shims (quando necessário)

Os executáveis de `fake-claude/` e `fake-gh/` não são versionados. Para recompilá-los no Windows:

```powershell
rustc desktop/e2e/fake-claude/claude-shim.rs -o desktop/e2e/fake-claude/claude.exe
rustc desktop/e2e/fake-gh/gh-shim.rs -o desktop/e2e/fake-gh/gh.exe
```
