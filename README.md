<div align="center">

# Vokia

**Local-first desktop workspace to orchestrate AI engineering teams — with Kanban, git worktrees, and live supervision.**

Every agent in Vokia runs locally on top of the CLIs and subscriptions you already have (**Claude Code**, **Codex**, **OpenCode**, **Gemini / Antigravity**, and custom providers) — with its own role, model tier, isolated worktree, MCP tools, and memory graph.
Delegate tasks like a real team. Watch every step live. Approve what matters.

![Tauri 2](https://img.shields.io/badge/Tauri-2.x-FFC131?logo=tauri&logoColor=black)
![Rust](https://img.shields.io/badge/Rust-stable-000000?logo=rust&logoColor=white)
![Vue 3](https://img.shields.io/badge/Vue-3.5-4FC08D?logo=vuedotjs&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-strict-3178C6?logo=typescript&logoColor=white)
![SQLite](https://img.shields.io/badge/SQLite-local--first-003B57?logo=sqlite&logoColor=white)
[![Release](https://img.shields.io/github/v/release/Eman134/Vokia?label=release&color=1084fe&cacheSeconds=300)](https://github.com/Eman134/Vokia/releases/latest)

<br>

<a href="https://github.com/Eman134/Vokia/releases/latest">
  <img src="https://img.shields.io/github/v/release/Eman134/Vokia?style=for-the-badge&label=%E2%AC%87%EF%B8%8F%20%20Download%20for%20Windows%20%28x64%29&labelColor=070707&color=4cc2ff&cacheSeconds=300" alt="Download latest Vokia for Windows (.exe)" height="40">
</a>

<sub>[latest release](https://github.com/Eman134/Vokia/releases/latest) &nbsp;·&nbsp; Windows x64 NSIS installer &nbsp;·&nbsp; signed auto-updater (`latest.json`) &nbsp;·&nbsp; [all releases](https://github.com/Eman134/Vokia/releases)</sub>

</div>

---

## Why Vokia

Most AI coding tools give you a single chat window. Vokia gives you an **orchestrated workspace** where a coordinator, a tech lead, specialists, and QA work together on real repositories:

- **Local-first & BYO subscriptions** — runs directly against your installed CLIs (`claude`, `codex`, `opencode`, `gemini`, or custom CLIs) with zero cloud lock-in.
- **Native MCP + `vokia-cli` fallback** — every session receives structured tools (`list_backlog`, `read_card`, `delegate`, `save_item_plan`, `submit_for_review`, `memory_graph_*`) and falls back cleanly to `vokia-cli` when native MCP isn't available.
- **Isolated execution** — parallel stages run in dedicated **git worktrees** so agents never trample each other's working tree.

---

## How Vokia compares

Most tools in the AI coding orchestrator ecosystem specialize in a single slice — terminal multiplexing (`cmux`), parallel worktree tiles (`Conductor`, `Paradev`, `Orca`), a task board (`Vibe Kanban`), or a single-vendor CLI (`Claude Code Agent Teams`, `OpenCode`). **Vokia's structural advantage** is unifying the entire engineering loop in one local-first desktop workspace:

| Capability | Vokia | Vibe Kanban | Conductor / Paradev / Orca | cmux / Claude Agent Teams | OpenCode / Zed |
| --- | --- | --- | --- | --- | --- |
| **Multi-provider CLIs (BYO)** | Claude, Codex, OpenCode, Gemini/ACP | Multi-CLI | Multi-CLI | CLI / Anthropic-centric | Model-agnostic harness / editor |
| **Git worktree isolation** | Per card & stage + port pool (`4100–4999`) | Per card | Per session / workspace | Worktree or local session | Local workspace |
| **Backlog, plans & acceptance criteria** | Built-in triage, breakdown & stage routing | Kanban cards | Prompt / workspace tiles | Terminal tasks | Editor / CLI loop |
| **Visual team & flow orchestration** | `FlowDiagram` + roles, layers & replicas | — | — | Subagent spawning | — |
| **Developer-in-the-loop controls** | Inline decision cards, live terminal, quotas | Log streaming | Diffs & tiles | Terminal multiplexing | Inline editor / CLI |
| **Persistent project memory** | Bi-temporal SQLite memory graph + learnings | — | — | Session / repo files | Context pins |

### Planned developer-control priorities

- **Review & Git loop:** unified per-worktree diff viewer, inline diff comments routed back to the stage agent, and 1-click merge / PR creation.
- **Deterministic quality gates:** automatic pre-review checks (`typecheck`, tests, lint) and turn-level Git checkpoints/rewind.
- **Runtime & multi-project ergonomics:** embedded web preview per worktree port, cross-project attention inbox, dependency-cache syncing, and `Ctrl+K` fast-path runs.

---

## Anatomy of a Vokia agent

![Anatomy of a Vokia agent: at the center, a request flowing from you to Ember, then to teams, the board and task threads, with what wakes it, how it thinks and what it knows on one side, and what it may do, what it uses and what it hands back on the other](docs/assets/vokia-anatomy.svg)

<details>
<summary>Text version</summary>

At the center is **how work flows**: your request goes to **Ember**, the only built-in agent, a general orchestrator that routes it to a team leader or agent and never does the work itself. **Teams** group your own agents by layer (leadership, implementation, review…), each with a leader. The leader triages and plans the request into cards on the project **board** (Triage, Backlog, In progress, In review, Done), and each active card opens a **task thread**, where the participating agents (and parallel instances such as `backend-2`) work on the card's own branch; child cards run as subthreads.

| Part | What it covers |
| --- | --- |
| **01 · Trigger** — what wakes it | A request in the action bar, an `@mention` or a direct chat · **Ember** routing it to the right leader · a card in triage or a stage freed by its dependencies · a teammate's `delegate` call · the watchdog resuming stalled stages |
| **02 · Model** — how it thinks | **Claude Code**, **Codex** (persistent app-server), **OpenCode** and **Gemini / Antigravity** (ACP) on your own subscription · Basic / Intermediate / Advanced tier and reasoning effort · fallback to the next provider on limits, with a 32 KB handoff |
| **03 · Context** — what it knows | Identity and instructions layered by team · the card's plan, stages and acceptance criteria · the bi-temporal memory graph · team, layers and flow · root `CLAUDE.md` / `AGENTS.md` and past threads |
| **04 · Guardrails** — what it may do | Planning / Manual / Auto / Bypass execution modes · risky commands wait for your decision · its own worktree, branch `vokia/<id>` and port · coordination tools for leaders only · quotas (warn at 75%, pause at 90%) |
| **05 · Tools** — what it uses | Its own CLI inside the worktree · the Vokia MCP tools · ~150 app commands on demand through `vokia-cli` · native or unified web search · channels and card threads |
| **06 · Delivery** — what it hands back | `submit_for_review`, approved or returned · commits on its own branch · artifacts linked to the card · durable memory and skill suggestions · tokens, cost and time per stage |

</details>

---

## Features

<table>
<tr>
<td width="50%" valign="top">

### 🧠 Multi-provider brains & automatic fallback

Pick a provider and model tier (**Basic**, **Intermediate**, **Advanced**) per agent — Claude Code, Codex, OpenCode, Gemini/Antigravity, or custom CLIs — with reasoning effort controls, quota tracking, and automatic fallback on rate limits or billing/auth failures.

</td>
<td width="50%" valign="top">

### 📋 Backlog, plans & stage routing

Turn requests into structured cards (`#plano-pronto`) with Fibonacci effort, acceptance criteria, and multi-stage batches (`#roteiro`). Stages auto-allocate owners (falling back to the team leader), sync progress in real time, and move cards to **In review** when ready.

</td>
</tr>
<tr>
<td width="50%" valign="top">

### 🙋 Inline approvals & final validation

Permission requests, ambiguous product questions, and final review gates (`Concluir` / `Devolver`) surface as structured decision cards right in the conversation and action bar — keeping you in control of risky edits, commands, and merges.

</td>
<td width="50%" valign="top">

### 🕸️ Orchestration flow & team map

Design visual execution graphs (`FlowDiagram`) connecting teams, roles, layers, and review gates. Watch live agent state (`thinking`, `sending`, `waiting for <Agent>`, `idle`), parallel replicas, and active worktrees on the team map.

</td>
</tr>
<tr>
<td width="50%" valign="top">

### 🧬 Project memory graph & learning

Persist architectural decisions, file maps, and patterns in a local SQLite **memory graph** (`memory_graph_query` / `memory_graph_save`), plus reviewable learning suggestions extracted from real runs.

</td>
<td width="50%" valign="top">

### 🌐 Channels, threads & bilingual UI

Separate `#geral`, `#triagem`, `#logs`, custom channels, direct agent chats, and card/stage threads — with full **PT-BR** and **EN-US** internationalization (`vue-i18n`), global search (`Cmd/Ctrl+K`), and live usage/cost analytics.

</td>
</tr>
</table>

---

## Architecture

- **`desktop/`**: Tauri 2 desktop app with **Vue 3 + TypeScript + Tailwind CSS** (`src/`) and **Rust** core (`src-tauri/`).
- **Rust core (`desktop/src-tauri/src/`)**:
  - `orchestrator/`: turn execution, continuation engine, batch/flow routing, prompts, validation, and session lifecycle.
  - `mcp/`: built-in local MCP server (`tools/mod.rs`, `backlog.rs`, `coordination.rs`, `artifacts.rs`) + `bin/vokia_cli.rs` CLI fallback.
  - `providers.rs` & `claude/` / `codex_app_server/` / `orchestrator/adapters/`: provider registry, ACP/JSONL/App-Server adapters, and usage readers.
  - `db/`: local SQLite persistence, migrations, backlog, plan artifacts, channels, memory graph, and usage telemetry.
  - `permissions/` & `projects/`: permission broker, git worktrees, branches, and workspace inspection.
- **Frontend (`desktop/src/`)**:
  - Unidirectional flow: `Component → Pinia Store (useX.ts) → Service (xApi.ts) → Tauri IPC`.
  - Design tokens in `desktop/src/styles/tokens.css` and complete `pt-BR` / `en-US` dictionaries in `desktop/src/i18n/locales/`.

---

## Development

### Prerequisites

- **Node.js** (20+) & **npm**
- **Rust** (`stable` toolchain)
- At least one supported CLI installed and authenticated (e.g., `claude`, `codex`, `opencode`, or `gemini`)

### Run in development

```bash
cd desktop
npm install
npm run tauri:dev
```

*(Auto-updater checks are disabled in dev mode.)*

### Checks & local build

```bash
# Frontend typecheck & production bundle
cd desktop
npm run typecheck
npm run build

# Rust checks & unit/integration tests
cd src-tauri
cargo check --bins
cargo test --quiet -- --skip live_session

# Local Windows NSIS installer (desktop/src-tauri/target/release/bundle/nsis)
cd ..
npm run tauri:build
```

---

## Releasing

1. Bump the version consistently in `desktop/package.json`, `desktop/package-lock.json`, `desktop/src-tauri/Cargo.toml`, and `desktop/src-tauri/Cargo.lock`.
2. Create an **annotated** tag `vX.Y.Z` with release notes in the tag message:
   ```bash
   git tag -a vX.Y.Z -m "Vokia vX.Y.Z ..."
   git push origin main vX.Y.Z
   ```
3. The [release workflow](.github/workflows/release.yml) builds `vokia-cli`, bundles and signs the Windows NSIS installer, generates `latest.json`, and creates a draft release.
4. Publish the release on GitHub (`latest`) so existing installations receive the update.

---

## Documentation

- [Product Vision (`docs/vokia-visao-de-produto.md`)](docs/vokia-visao-de-produto.md)
