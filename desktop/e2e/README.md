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

## Jornada completa com o Claude real

`bash e2e/fluxo-jornada-real-rodar.sh` percorre o app num único teste como um usuário: escreve no chat, clica nos cartões e nos botões e lê a tela, com o `claude` instalado na máquina nos agentes. Passa por canais, threads (avulsas, que respondem sobre o código, abrem decisão e viram card, e de card), memória, decisões, cards, sprint, checklist, triagem, execução em etapas, revisão e protótipo. Comandos do app só são chamados na preparação (pasta e modelo) e para conferir o resultado. **Gasta a franquia da conta.** `E2E_MODEL` troca o modelo (padrão: `haiku`). Os cenários ficam em `e2e/jornada/`; o resultado sai em `RESULTADO-fluxo-jornada-real.md`.

## Limpeza ao final

Os drivers que sobem o app (`fases-rodar.sh`, `frontend-visual-rodar-comum.sh` e os `*-rodar.sh` avulsos) incluem `limpeza-comum.sh`. O build vai para o alvo compartilhado persistente `%LOCALAPPDATA%\Temp\vokia-e2e-target\shared` (evitando recompilar ~3 GB de crates do zero a cada roteiro) e, na saída, `e2e_limpar` apaga os shims do roteiro (`%LOCALAPPDATA%\Temp\vokia-e2e-shim\<identificador>`) e os dados do identificador de teste em `%APPDATA%` e `%LOCALAPPDATA%`. Ficam só as evidências e o cache de build compartilhado. Para manter também os dados/shims (inspecionar o estado final), rode com `E2E_KEEP_ARTIFACTS=1`; para limpar o alvo compartilhado dos E2Es, rode com `E2E_CLEAN_TARGET=1`.

## Compilando os shims (quando necessário)

Os drivers compilam os shims sozinhos, com `e2e_shim claude` ou `e2e_shim gh` (em `limpeza-comum.sh`), numa pasta própria de cada roteiro. Para compilá-los à mão no Windows:

```powershell
rustc desktop/e2e/fake-claude/claude-shim.rs -o desktop/e2e/fake-claude/claude.exe
rustc desktop/e2e/fake-gh/gh-shim.rs -o desktop/e2e/fake-gh/gh.exe
```
