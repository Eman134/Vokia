<div align="center">

<h1>
  <img src="desktop/src-tauri/icons/128x128.png" alt="Vokia" width="52" valign="middle" /> Vokia
</h1>

<p>
  <img src="https://img.shields.io/badge/Tauri-2.x-FFC131?logo=tauri&logoColor=black" alt="Tauri 2" />
  <img src="https://img.shields.io/badge/Rust-stable-000000?logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/Vue-3.5-4FC08D?logo=vuedotjs&logoColor=white" alt="Vue 3" />
  <img src="https://img.shields.io/badge/TypeScript-strict-3178C6?logo=typescript&logoColor=white" alt="TypeScript" />
  <img src="https://img.shields.io/badge/SQLite-local--first-003B57?logo=sqlite&logoColor=white" alt="SQLite" />
  <a href="https://github.com/Eman134/Vokia/releases/latest"><img src="https://img.shields.io/github/v/release/Eman134/Vokia?label=release&color=1084fe&cacheSeconds=300" alt="Release" /></a>
</p>

<h2>AI engineering teams inside your local workspace.</h2>

<p>
  Local-first &amp; source-available. Bring your own CLIs and subscriptions (<strong>Claude Code</strong>, <strong>Codex</strong>, <strong>OpenCode</strong>, <strong>Gemini / Antigravity</strong>). Organize agents into layered teams, isolate every card in its own git worktree, review diffs inline, and supervise every step live across multiple projects.
</p>

<p>
  <a href="https://github.com/Eman134/Vokia/releases/latest">
    <img src="https://img.shields.io/github/v/release/Eman134/Vokia?style=for-the-badge&label=%E2%AC%87%EF%B8%8F%20%20Download%20for%20Windows%20%28x64%29&labelColor=070707&color=4cc2ff&cacheSeconds=300" alt="Download latest Vokia for Windows (.exe)" height="40" />
  </a>
</p>

<sub><a href="https://github.com/Eman134/Vokia/releases/latest">latest release</a> &nbsp;·&nbsp; Windows x64 (<code>.exe</code>) &nbsp;·&nbsp; macOS Apple Silicon (planned) &nbsp;·&nbsp; signed auto-updater (<code>latest.json</code>) &nbsp;·&nbsp; <a href="docs/vokia-visao-de-produto.md">Product Vision →</a></sub>

<!-- Hero demo slot: record docs/assets/readme-hero.webp (or .gif) and uncomment below
<br /><br />
<picture>
  <source srcset="docs/assets/readme-hero.webp" type="image/webp" />
  <img src="docs/assets/readme-hero.gif" alt="Vokia desktop workspace overview" width="960" />
</picture>
-->

</div>

---

## Why Vokia (and where other tools fall short)

Most AI coding tools solve only one slice of the workflow and leave the coordination burden on you:

- **Terminal multiplexers &amp; raw agent CLIs** (`cmux`, `Claude Code Agent Teams`, multiple terminal tabs) force you to track 5–10 sessions in your head — losing sight of who is doing what, which agent is blocked waiting for a decision, and forcing manual copy-paste between implementation, review, and QA.
- **Parallel worktree tile runners** (`Conductor`, `Paradev`, `Orca`) isolate sessions into separate worktrees, but stop at *parallel chat tiles*: there is no built-in Kanban backlog, no dependency-aware stage routing, no visual team hierarchy/gateways, and no persistent project memory shared across tasks.
- **Lightweight Kanban wrappers** (`Vibe Kanban`) give you a board, but lack a mature orchestration engine (anti-abandonment, loop detection, parallel agent replicas, cost/quota-aware routing) and lack structured artifacts or bi-temporal memory.
- **Single-vendor lock-in &amp; quota walls** stall your work the moment a 5-hour or weekly rate limit hits, with no automatic handoff to another provider.

**Vokia unifies the entire engineering loop** in one local-first desktop app: planning, multi-agent orchestration, isolated worktrees, inline diff &amp; review, artifacts, persistent memory, and multi-provider failover.

---

## Features

<!-- Each row below has a commented <picture> slot ready for a .webp or .gif recording in docs/assets/readme-features/ -->

<table>
<tr>
<td width="58%" valign="middle">

### Mature Multi-Agent Orchestration

Hand any request to **Ember**, the built-in coordinator. It routes work to your team leaders (**Axiom**, **Vexa**, **Kairo**, **Sentry**, **Oracle**), executes your visual `FlowDiagram` across **Leadership**, **Implementation**, and **Review** layers with **decision, parallel, and join gateways**, and scales parallel replicas (`backend-2`) with card affinity.

- **Anti-abandonment &amp; loop protection:** automatically resumes agents that stall with open stages or compact mid-turn, protects user-approved plans, distills verbose shell output, and halts after 3 repeated steps, 3 refusals, or 3 turns without progress.
- **Crash recovery &amp; Advisor:** reconstructs interrupted runs from the delegation chain without duplicating messages, while the built-in **Advisor** recommends model tiers per stage, reviews delegations with fix loops, and audits deliveries before closing.
- **Vokia Decision:** local scoring engine (1/4–4/4 ring) that evaluates prompt, plan, and delegation quality and learns routing from outcomes.

[Anatomy →](#anatomy-of-a-vokia-agent) · [Product Vision →](docs/vokia-visao-de-produto.md)

</td>
<td width="42%" align="center" valign="middle">
  <sub>🎬 <i>Recording slot: <code>docs/assets/readme-features/orchestration.webp</code> (or <code>.gif</code>)</i></sub>
  <!--
  <picture>
    <source srcset="docs/assets/readme-features/orchestration.webp" type="image/webp" />
    <img src="docs/assets/readme-features/orchestration.gif" alt="Visual multi-agent orchestration flow from Ember through team layers and parallel replicas" width="100%" />
  </picture>
  -->
</td>
</tr>
<tr>
<td width="58%" valign="middle">

### Threads, Channels &amp; Structured Cards

Work stays organized instead of disappearing into ephemeral chat windows:

- **Kanban Cards (`T1…Tn`):** Backlog, Ready, In progress, In review, and Done columns with parent/child cards, Fibonacci effort, sprints, labels, acceptance criteria checklists, and human-vs-AI time &amp; cost comparison.
- **Scoped Channels &amp; Threads:** `#geral`, `#triagem`, `#logs`, custom channels, free threads, and **per-card threads + subthreads** with persisted unread state, auto-titling, live turn plans (`TurnPlan`), run cards, subprocess trees, tool labels, and token/cost telemetry.
- **Mid-turn control:** send `/btw` side-questions without interrupting work, `steer` an active agent mid-turn, reorder/edit queued requests, or open any mentioned card, file, or artifact inline in the side panel.

</td>
<td width="42%" align="center" valign="middle">
  <sub>🎬 <i>Recording slot: <code>docs/assets/readme-features/threads-cards.webp</code> (or <code>.gif</code>)</i></sub>
  <!--
  <picture>
    <source srcset="docs/assets/readme-features/threads-cards.webp" type="image/webp" />
    <img src="docs/assets/readme-features/threads-cards.gif" alt="Kanban cards, scoped channels, and per-card agent threads" width="100%" />
  </picture>
  -->
</td>
</tr>
<tr>
<td width="58%" valign="middle">

### Voice Calls &amp; Live Dictation

Talk to your agents naturally without breaking flow:

- **Call agents from anywhere:** start a voice call directly from the Action Bar on any screen — requests route to the active thread, prototype, or Ember in the current channel, and finish with an automatic **call recap card** tracking every request and outcome.
- **Live dictation:** stream spoken words directly into the composer with real-time preview and adjustable intent timing (*Direct*, *Balanced*, *Careful*).
- **Pluggable transcription engines:** run locally with built-in **Whisper** (`whisper-server` with downloadable Tiny–Large v3 Turbo models) or **Hex**, or connect **OpenAI-compatible APIs**, **Deepgram**, or any **custom CLI**.

</td>
<td width="42%" align="center" valign="middle">
  <sub>🎬 <i>Recording slot: <code>docs/assets/readme-features/voice-calls.webp</code> (or <code>.gif</code>)</i></sub>
  <!--
  <picture>
    <source srcset="docs/assets/readme-features/voice-calls.webp" type="image/webp" />
    <img src="docs/assets/readme-features/voice-calls.gif" alt="Voice call with agents from the Action Bar and live dictation" width="100%" />
  </picture>
  -->
</td>
</tr>
<tr>
<td width="58%" valign="middle">

### Diff, File Explorer &amp; Embedded Terminal

Inspect, edit, and ship agent changes without switching tools:

- **Per-card &amp; per-worktree diffs:** switch between any card's worktree with diff totals, checkout safety guards (never discarding modified files), **Changes**, and **Commit History** (`CommitTreePanel`) tabs.
- **Inline diff comments &amp; Git loop:** click any diff line to route feedback straight to the responsible agent's thread, and stage, commit, checkout branches, sync (pull/push), or undo the last commit inline.
- **Workspace Explorer &amp; PTY Terminals:** browse files, preview/edit code with syntax highlighting and selection actions, and run embedded `xterm.js` PTY terminals right inside the workspace.

</td>
<td width="42%" align="center" valign="middle">
  <sub>🎬 <i>Recording slot: <code>docs/assets/readme-features/diff-review.webp</code> (or <code>.gif</code>)</i></sub>
  <!--
  <picture>
    <source srcset="docs/assets/readme-features/diff-review.webp" type="image/webp" />
    <img src="docs/assets/readme-features/diff-review.gif" alt="Per-worktree diff viewer with inline comments, file explorer, and embedded terminal" width="100%" />
  </picture>
  -->
</td>
</tr>
<tr>
<td width="58%" valign="middle">

### Artifacts, Interactive Prototypes &amp; Execution Plans

Every plan, spec, prototype, link, and generated file becomes a first-class, traceable artifact:

- **9 artifact types:** **Plan**, **Document**, **Specification**, **Checklist**, **Architecture**, **Decision**, **Prototype**, **File**, and **Link** — organized in groups with version history and restore.
- **Interactive Prototype Canvas:** iterate on live HTML/UI prototypes with pan/zoom, layers, inline edit boxes, side-by-side compare, code drawer, and voice/Action Bar edits linked to a dedicated prototype thread.
- **Drop links &amp; files with safe triage:** drag-and-drop URLs or files as artifacts and triage third-party content in a **tool-less isolated session** on any CLI (Claude, Codex, OpenCode, Gemini/Antigravity, or custom CLI), plus Markdown export/import (`vokia-plano`).

</td>
<td width="42%" align="center" valign="middle">
  <sub>🎬 <i>Recording slot: <code>docs/assets/readme-features/artifacts.webp</code> (or <code>.gif</code>)</i></sub>
  <!--
  <picture>
    <source srcset="docs/assets/readme-features/artifacts.webp" type="image/webp" />
    <img src="docs/assets/readme-features/artifacts.gif" alt="Artifacts workspace with interactive prototypes, execution plans, and Markdown export" width="100%" />
  </picture>
  -->
</td>
</tr>
<tr>
<td width="58%" valign="middle">

### Isolated Git Worktrees &amp; Port Pool

Every active card runs in its own **git worktree** (`vokia/<id>`) with an allocated local port (`VOKIA_PORT` in `4100–4999`). Configure per-project setup and teardown hooks (`VOKIA_WORKTREE_PATH`, `VOKIA_PROJECT_ROOT`, `VOKIA_CARD_ID`, `VOKIA_PORT`) so multiple agents edit, build, and test concurrently without stepping on each other — with automatic cleanup when a card finishes.

</td>
<td width="42%" align="center" valign="middle">
  <sub>🎬 <i>Recording slot: <code>docs/assets/readme-features/worktrees.webp</code> (or <code>.gif</code>)</i></sub>
  <!--
  <picture>
    <source srcset="docs/assets/readme-features/worktrees.webp" type="image/webp" />
    <img src="docs/assets/readme-features/worktrees.gif" alt="Parallel isolated git worktrees with dedicated branches and local ports" width="100%" />
  </picture>
  -->
</td>
</tr>
<tr>
<td width="58%" valign="middle">

### Multi-Project Workspace, Side Panel &amp; Guardrails

Manage multiple local repositories or GitHub clones (`gh`) from a **unified single sidebar** — each with its own pinned status, icon, color, team topology, and permission rules — paired with an **adaptable side panel** and a **Settings modal**:

- **4 Execution Modes (Global → Project → Thread):** switch between **Planning** (read-only), **Manual** (approve every command), **Auto** (safe local actions auto-approved, risky ones prompt), and **Bypass** with per-thread overrides synced between the Action Bar and composer.
- **Persistent Action Bar:** anchored at the bottom center to launch requests (`@agent`, `#card`, `/triar`, `/iniciar`, `/btw`), start voice calls, answer inline decisions, and monitor parallel agents in *Happening now*.

</td>
<td width="42%" align="center" valign="middle">
  <sub>🎬 <i>Recording slot: <code>docs/assets/readme-features/multi-project.webp</code> (or <code>.gif</code>)</i></sub>
  <!--
  <picture>
    <source srcset="docs/assets/readme-features/multi-project.webp" type="image/webp" />
    <img src="docs/assets/readme-features/multi-project.gif" alt="Multi-project rail, execution modes, and persistent Action Bar" width="100%" />
  </picture>
  -->
</td>
</tr>
<tr>
<td width="58%" valign="middle">

### Multi-Provider Brains, Quotas &amp; Auto-Fallback

Run agents on your own CLI subscriptions (**Claude Code**, **Codex** persistent app-server, **OpenCode** ACP, **Gemini / Antigravity** ACP, or custom CLIs) with **Basic / Intermediate / Advanced** tiers and reasoning effort controls. Real quota readers monitor 5-hour, daily, weekly, and monthly windows (warn at 75%, optional auto-pause at 90%, **Economic Mode** tier capping), and automatically fail over to the next provider with a **32 KB handoff packet**.

</td>
<td width="42%" align="center" valign="middle">
  <sub>🎬 <i>Recording slot: <code>docs/assets/readme-features/providers.webp</code> (or <code>.gif</code>)</i></sub>
  <!--
  <picture>
    <source srcset="docs/assets/readme-features/providers.webp" type="image/webp" />
    <img src="docs/assets/readme-features/providers.gif" alt="Multi-provider CLI configuration with model tiers, quota bars, and auto-fallback" width="100%" />
  </picture>
  -->
</td>
</tr>
<tr>
<td width="58%" valign="middle">

### Bi-Temporal Memory Graph &amp; Skill Learning

Persist architectural decisions, module maps, and patterns in a local SQLite **bi-temporal memory graph** (`valid_from`, `valid_until`, `superseded_by`) organized by wings, rooms, and drawers — with fail-closed file verification (`memory_graph_save`) and interactive graph inspection. Background review automatically extracts durable memories and reviewable `SKILL.md` suggestions from real runs.

</td>
<td width="42%" align="center" valign="middle">
  <sub>🎬 <i>Recording slot: <code>docs/assets/readme-features/memory-graph.webp</code> (or <code>.gif</code>)</i></sub>
  <!--
  <picture>
    <source srcset="docs/assets/readme-features/memory-graph.webp" type="image/webp" />
    <img src="docs/assets/readme-features/memory-graph.gif" alt="Bi-temporal SQLite memory graph visualization and skill learning inspector" width="100%" />
  </picture>
  -->
</td>
</tr>
</table>

---

## Supported CLIs &amp; Tools

<p align="center">
  <kbd><img src="https://www.google.com/s2/favicons?domain=claude.ai&sz=64" alt="Claude Code" width="16" valign="middle" /> Claude Code</kbd> &nbsp;
  <kbd><img src="https://www.google.com/s2/favicons?domain=openai.com&sz=64" alt="Codex" width="16" valign="middle" /> Codex</kbd> &nbsp;
  <kbd><img src="https://www.google.com/s2/favicons?domain=opencode.ai&sz=64" alt="OpenCode" width="16" valign="middle" /> OpenCode</kbd> &nbsp;
  <kbd><img src="https://www.google.com/s2/favicons?domain=gemini.google.com&sz=64" alt="Gemini" width="16" valign="middle" /> Gemini / Antigravity</kbd> &nbsp;
  <kbd>+ any custom CLI</kbd>
</p>

<p align="center">
  <sub>Every session receives native MCP tools (<code>list_backlog</code>, <code>read_card</code>, <code>delegate</code>, <code>save_item_plan</code>, <code>submit_for_review</code>, <code>memory_graph_*</code>) and falls back cleanly to <code>vokia-cli</code> (~290 app commands on demand) when native MCP isn't available. Full <strong>PT-BR</strong> &amp; <strong>EN-US</strong> i18n across UI, backend prompts, MCP tools, and CLI output, FTS5 global search (<code>Cmd/Ctrl+K</code>), and live usage/cost analytics.</sub>
</p>

---

## Anatomy of a Vokia agent

![Anatomy of a Vokia agent: at the center, a request flowing from you to Ember, then to teams, the board and task threads, with what wakes it, how it thinks and what it knows on one side, and what it may do, what it uses and what it hands back on the other](docs/assets/vokia-anatomy.svg)

<details>
<summary>Text version</summary>

At the center is **how work flows**: your request goes to **Ember**, the only built-in agent, a general orchestrator that routes it to a team leader or agent and never does the work itself. **Teams** group your own agents by layer (leadership, implementation, review…), each with a leader. The leader triages and plans the request into cards on the project **board** (Triage, Backlog, In progress, In review, Done), and each active card opens a **task thread**, where the participating agents (and parallel instances such as `backend-2`) work on the card's own branch; child cards run as subthreads.

| Part | What it covers |
| --- | --- |
| **01 · Trigger** — what wakes it | A text or voice call request in the Action Bar, or an `@mention` in a channel or thread · **Ember** routing it to the right leader · a card in triage or a stage freed by its dependencies · a teammate's `delegate` call · the watchdog resuming stalled stages |
| **02 · Model** — how it thinks | **Claude Code**, **Codex** (persistent app-server), **OpenCode** and **Gemini / Antigravity** (ACP) on your own subscription · Basic / Intermediate / Advanced tier and reasoning effort · fallback to the next provider on limits, with a 32 KB handoff |
| **03 · Context** — what it knows | Identity and instructions layered by team · the card's plan, stages and acceptance criteria · the bi-temporal memory graph · team, layers and flow · root `CLAUDE.md` / `AGENTS.md` and past threads |
| **04 · Guardrails** — what it may do | Planning / Manual / Auto / Bypass execution modes (global → project → thread) · risky commands wait for your decision · tool-less isolation for third-party content triage · its own worktree, branch `vokia/<id>` and port · coordination tools for leaders only · quotas (warn at 75%, pause at 90%) |
| **05 · Tools** — what it uses | Its own CLI inside the worktree · the Vokia MCP tools · ~290 app commands on demand through `vokia-cli` · native or unified web search · channels and card threads |
| **06 · Delivery** — what it hands back | `submit_for_review`, approved or returned · commits on its own branch · artifacts &amp; interactive prototypes linked to the card · call recap cards · durable memory and skill suggestions · tokens, cost and time per stage |

</details>

---

## How Vokia compares

| Capability | Vokia | Vibe Kanban | Conductor / Paradev / Orca | cmux / Claude Agent Teams | OpenCode / Zed |
| --- | --- | --- | --- | --- | --- |
| **Multi-provider CLIs (BYO)** | Claude, Codex, OpenCode, Gemini/ACP + failover | Multi-CLI | Multi-CLI | CLI / Anthropic-centric | Model-agnostic harness / editor |
| **Git worktree isolation** | Per card &amp; stage + port pool (`4100–4999`) | Per card | Per session / workspace | Worktree or local session | Local workspace |
| **Backlog, plans &amp; acceptance criteria** | Built-in triage, breakdown, stages &amp; sprints | Kanban cards | Prompt / workspace tiles | Terminal tasks | Editor / CLI loop |
| **Visual team &amp; flow orchestration** | `FlowDiagram` + gateways, layers, replicas &amp; anti-abandonment | — | — | Subagent spawning | — |
| **Diff, review &amp; workspace** | Per-worktree diffs, commit tree, inline comments, file explorer &amp; PTY terminals | Log streaming | Diffs &amp; tiles | Terminal multiplexing | Inline editor / CLI |
| **Artifacts, prototypes &amp; memory** | 9 artifact types (incl. interactive prototypes), bi-temporal SQLite memory graph &amp; `SKILL.md` | — | — | Session / repo files | Context pins |
| **Voice &amp; dictation** | Voice calls from any screen + live dictation (Whisper, Hex, OpenAI, Deepgram, CLI) | — | — | — | — |
| **Multi-project &amp; quota guardrails** | Unified sidebar, adaptable side panel, 4 scoped execution modes, Economic Mode &amp; 32 KB handoff | Basic project list | Workspace switcher | Per-terminal | Per-window |

---

## Architecture

- **`desktop/`**: Tauri 2 desktop app with **Vue 3 + TypeScript + Tailwind CSS v4 + Vite 8** (`src/`) and **Rust** core (`src-tauri/`).
- **Rust core (`desktop/src-tauri/src/`)**:
  - `orchestrator/` &amp; `orchestration/`: turn execution, continuation engine, batch/flow routing, Advisor (model tiers, delegation review &amp; fix loops, audits), anti-abandonment, loop detection, and session lifecycle.
  - `commands/` (`dispatcher/catalog.rs`, `routes/`, `schemas/`, `scope.rs`): unified command dispatcher exposing ~290 scoped commands across Tauri IPC, MCP, and CLI.
  - `mcp/`: built-in local MCP server (`tools/mod.rs`, `tools/backlog/`, `tools/coordination/`, `tools/artifacts.rs`, `tools/shell_distill.rs`) + `vokia_cli/` CLI fallback (`vokia-cli`).
  - `providers/` &amp; `orchestrator/adapters/`: provider registry, ACP/JSONL/App-Server adapters, tool-less triage isolation, fallback chain, and real usage/quota readers.
  - `whisper/` &amp; `pty/`: local `whisper-server` + pluggable transcription engines (Whisper, Hex, OpenAI-compatible, Deepgram, custom CLI) and embedded PTY terminals.
  - `db/`: local SQLite persistence with FTS5 search, migrations, backlog, plan/document/prototype artifacts, channels, unread state, bi-temporal memory graph, and usage telemetry.
  - `permissions/`, `projects/`, &amp; `i18n/`: permission broker, git worktrees, branches, workspace inspection, and backend locales (`desktop/src-tauri/locales/{pt-BR,en-US}/`).
- **Frontend (`desktop/src/`)**:
  - Feature-sliced architecture (`desktop/src/features/*`) with unidirectional flow: `Component → Pinia Store (useX.ts) → Service (xApi.ts) → Tauri IPC`.
  - Design system primitives in `desktop/src/ui/` (documented in [`docs/design-system.html`](docs/design-system.html)), tokens in `desktop/src/styles/tokens.css`, and split domain dictionaries in `desktop/src/i18n/locales/{pt-BR,en-US}/`.

---

## Development

### Prerequisites

- **Node.js** (20+) &amp; **npm**
- **Rust** (`stable` toolchain)
- At least one supported CLI installed and authenticated (e.g., `claude`, `codex`, `opencode`, or `gemini`)

### Run in development

```bash
cd desktop
npm install
npm run tauri:dev
```

*(Auto-updater checks are disabled in dev mode.)*

### Checks &amp; local build

```bash
# Frontend typecheck, validation tests & production bundle
cd desktop
npm run typecheck
npm test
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

Development happens on `develop` and merges into `main` via Pull Request.

1. Bump the version consistently in `desktop/package.json`, `desktop/package-lock.json`, and `desktop/src-tauri/Cargo.toml`, and sync `desktop/src-tauri/Cargo.lock`.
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
- [Roadmap (`docs/roadmap.md`)](docs/roadmap.md)
- [Design System (`docs/design-system.html`)](docs/design-system.html)

---

## License

**All Rights Reserved.** Vokia is **proprietary, source-available software** — not open source. Forking, redistributing, commercializing, or creating derivative works/products from this codebase is strictly prohibited without prior written permission. See [LICENSE](LICENSE) for the full terms.
