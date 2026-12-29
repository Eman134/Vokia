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
  &nbsp;
  <a href="https://github.com/Eman134/Vokia/releases/latest">
    <img src="https://img.shields.io/github/v/release/Eman134/Vokia?style=for-the-badge&label=%E2%AC%87%EF%B8%8F%20%20Download%20for%20Linux%20%28x64%29&labelColor=070707&color=f5a623&cacheSeconds=300" alt="Download latest Vokia for Linux (.AppImage / .deb)" height="40" />
  </a>
</p>

<sub><a href="https://github.com/Eman134/Vokia/releases/latest">latest release</a> &nbsp;·&nbsp; Windows x64 (<code>.exe</code>) &nbsp;·&nbsp; Linux x64 (<code>.AppImage</code> / <code>.deb</code>) &nbsp;·&nbsp; macOS Apple Silicon (planned) &nbsp;·&nbsp; signed auto-updater (<code>latest.json</code>) &nbsp;·&nbsp; <a href="docs/vokia-visao-de-produto.md">Product Vision →</a></sub>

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

- **Kanban Cards (`T1…Tn`):** Backlog, Ready, In progress, In review, and Done columns with parent/child cards, Fibonacci effort, milestones, labels, acceptance criteria checklists, and human-vs-AI time &amp; cost comparison.
- **Issues in, PRs out:** import GitHub and Linear issues as cards, start from an issue or PR, run the project checks before review, and open and track the PR from the card.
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
- **Interactive Prototype Canvas:** iterate on live, multi-screen HTML/CSS/JS prototypes with real interaction, pan/zoom from anywhere, resizable screens, layers, pinned comments, per-turn history with undo, side-by-side compare, a code drawer, and voice/Action Bar edits linked to a dedicated prototype thread.
- **Point at anything:** select elements or drag over any area, and the agent gets the exact code snippet, the component, nearby elements, and other screens that repeat it — so it edits the right spot first and similar ones next.
- **Portable prototypes:** export every screen, component, and asset as a single `.zip` with a browsable preview, and import it into any project.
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

Every active card runs in its own **git worktree** (`vokia/<id>`) with an allocated local port (`VOKIA_PORT` in `4100–4999`). Configure per-project setup and teardown hooks (`VOKIA_WORKTREE_PATH`, `VOKIA_PROJECT_ROOT`, `VOKIA_CARD_ID`, `VOKIA_PORT`) so multiple agents edit, build, and test concurrently without stepping on each other — with automatic cleanup when a card finishes. Start a worktree from any branch, commit, PR, or another worktree, copy ignored files with `.worktreeinclude`, and use per-turn **checkpoints** to restore the code to before any agent turn.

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
- **Inbox, Quick Run &amp; Keep awake:** see decisions, reviews, and errors from every project in one place, fire one-off tasks with `Cmd/Ctrl+Shift+K`, and keep the computer awake while agents work.
- **Portable teams:** copy agents, roles, and flows between projects or export them as a bundle.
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

- **Connectors &amp; web:** plug external **MCP servers** into your agents from a catalog or a `.mcp.json`, and give every provider web search plus page, PDF, and Office reading as Markdown.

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

### Built-in Bi-Temporal Memory Graph &amp; Skill Learning

Persistent, visual project memory out of the box — **no external note app (like Obsidian) and no third-party memory MCP server to wire up**:

- **Zero-setup local SQLite graph:** stored inside your workspace database and automatically available to every agent session (Claude, Codex, OpenCode, Gemini) through Vokia's built-in MCP tools (`memory_graph_*`) and `vokia-cli`, paired with a local `find_symbol` code index.
- **Bi-temporal validity &amp; fail-closed evidence:** facts are organized by **wings, rooms, and drawers** with `valid_from`, `valid_until`, and `superseded_by` timestamps. When architecture changes, newer facts supersede old ones instead of letting stale notes poison prompts, and `memory_graph_save` verifies cited file paths exist before persisting.
- **Self-maintaining &amp; visual:** background review extracts durable memories and reviewable `SKILL.md` drafts from real runs with automatic deduplication, redaction, and cleanup — and you can explore, filter, and compact clusters visually in the built-in interactive **Context Graph**.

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

![Anatomy of a Vokia agent: at the center, work flows from you via text, voice call, @mention or file/URL drop to Ember, project-scoped flows, the Kanban board, task threads/subthreads and cardless free threads, surrounded by Trigger, Model, Context, Guardrails, Tools and Delivery](docs/assets/vokia-anatomy.svg)

<details>
<summary>Text version</summary>

At the center is **how work flows**:

- **Structured work (cards &amp; flows):** your request — typed in the Action Bar, spoken in a voice call, `@mentioned`, or dropped as a file/URL — goes to **Ember**, the only built-in agent, a general orchestrator that routes it to your **project-scoped flows** and never does the work itself. Each flow organizes your agents by layer (leadership, implementation, review…) with decision, parallel, and join gateways under a flow leader, with the **Advisor** reviewing delegations. The flow leader triages and plans the request into cards on the **board** (Triage, Backlog, In progress, In review, Done), and each active card opens a **task thread** on its own branch (`vokia/<id>`) with a live run card, protected user plan, parallel instances (`backend-2`), and child **subthreads**.
- **Quick work (free threads):** when you don't need a card, open a **cardless free thread**, pick any provider/model directly (Claude, Codex, Gemini, OpenCode, or custom CLI), optionally attach a worktree, and talk by text or voice call.

| Part | What it covers |
| --- | --- |
| **01 · Trigger** — what wakes it | Text or voice call from any screen, `@mention` in a channel/thread, or a free thread · **Ember** routing to the right flow · a card in triage or a stage unlocked by dependencies · an agent's `delegate` call (reviewed by **Advisor**) · the watchdog resuming stalled or crashed turns |
| **02 · Model** — how it thinks | **Claude Code**, **Codex** (persistent app-server), **OpenCode** and **Gemini / Antigravity** (ACP + custom CLIs) on your own subscription · Basic / Intermediate / Advanced tiers, effort slider &amp; **Economic Mode** · auto-fallback to the next provider on quota limits with a **32 KB handoff** |
| **03 · Context** — what it knows | Project-scoped identity, flow layers, leader and arrows · protected user plan, stages and acceptance criteria · bi-temporal **memory graph** + local `find_symbol` code index · linked artifacts, dropped files/URLs and interactive prototypes · `CLAUDE.md` / `AGENTS.md`, distilled shell output and past threads |
| **04 · Guardrails** — what it may do | **Planning / Manual / Auto / Bypass** execution modes scoped Global → Project → Thread · risky commands wait for approval; untrusted links/files triage in a **tool-less** session · isolated git worktree (`vokia/<id>`), port pool and safe checkout · leader-only coordination tools + **Advisor** delegation review &amp; fix loop · quotas (warn 75%, pause 90%), loop detection &amp; plan protection |
| **05 · Tools** — what it uses | Its own CLI &amp; embedded PTY inside the worktree · slim native **Vokia MCP** tools · **~290** app commands discovered on demand via `vokia-cli` · local `find_symbol` index + native or unified `web_search` · `#geral`, `#triagem`, card/free threads &amp; pluggable voice dictation |
| **06 · Delivery** — what it hands back | `submit_for_review`, inline diff comments and commit tree · commits on `vokia/<id>` with live run card &amp; subprocess tree · 9 artifact types, interactive prototypes &amp; **call recap cards** · verified bi-temporal memory facts &amp; reviewable `SKILL.md` drafts · tokens, cost, time per stage &amp; **Vokia Decision** score |

</details>

---

## How Vokia compares

![How Vokia compares with Claude Desktop, Vibe Kanban, Conductor, Paradev, Orca, cmux, Claude Agent Teams, OpenCode and Zed across 12 capabilities and trade-offs including multi-provider failover, worktrees, backlog, visual flows, threads, diff and PTY, artifacts and prototypes, memory graph, voice calls, quota guardrails, full IDE editing, and OS support](docs/assets/vokia-compares.svg)

<details>
<summary>Text version</summary>

| Capability &amp; proposal | Vokia | Claude Desktop | Vibe Kanban | Conductor / Paradev / Orca | cmux / Claude Agent Teams | OpenCode / Zed |
| --- | --- | --- | --- | --- | --- | --- |
| **Multi-provider CLIs &amp; auto-failover** | Claude, Codex, OpenCode, Gemini/ACP + 32 KB failover | Anthropic only | Multi-CLI | Multi-CLI | CLI / Claude-centric | Any model / API |
| **Isolated git worktrees &amp; port pool** | Per card &amp; stage + port pool (`4100–4999`) &amp; hooks | Code sessions | Per card | Per workspace | Optional | — |
| **Backlog, plans &amp; acceptance criteria** | Built-in triage, breakdown, stages, milestones &amp; protected plans | — | Kanban cards | — | Task lists | — |
| **Visual flow orchestration &amp; Advisor** | `FlowDiagram` + gateways, layers, replicas, Advisor &amp; anti-abandonment | — | — | Worker DAGs (Orca) | Subagents / teams | — |
| **Channels, card threads &amp; free threads** | Scoped channels, card threads/subthreads, cardless free threads, `/btw` &amp; steer | Chats &amp; projects | Per-card logs | Parallel tiles | Terminal panes | Chat threads |
| **Diff, inline review &amp; PTY workspace** | Per-worktree diffs, commit tree, inline comments, explorer &amp; xterm PTY | Basic diffs | Diffs &amp; logs | Diffs + terminals | Terminal multiplexer | Native diff / editor |
| **Artifacts &amp; interactive prototypes** | 9 artifact types, live HTML prototype canvas &amp; tool-less triage | Artifacts &amp; Claude Design | — | — | — | — |
| **Memory graph, symbols &amp; skill learning** | Built-in bi-temporal SQLite graph, `find_symbol` &amp; `SKILL.md` (no Obsidian or external MCP needed) | Memory &amp; skills | — | — | `CLAUDE.md` / files | Context pins / rules |
| **Voice calls &amp; live dictation** | Voice calls from any screen, call recaps &amp; pluggable Whisper / API | Voice mode | — | — | — | — |
| **Multi-project, modes &amp; quota guardrails** | Global → Project → Thread modes, real quota bars &amp; Economic Mode | Projects &amp; modes | Project list | Workspaces | Per-terminal | Per-window |
| **Full code editor, LSP &amp; autocomplete** | Preview &amp; quick edit (pairs with your IDE) | — | — | — | — | Native IDE (Zed) |
| **Cross-platform OS (Win · macOS · Linux)** | Windows x64 &amp; Linux x64 today (macOS Apple Silicon planned) | Windows / macOS | Cross-platform | macOS / Windows | Cross-platform | Cross-platform |

</details>

---

## Architecture

![Vokia macro architecture: Vue 3, TypeScript, Tailwind v4 and Pinia desktop frontend connected via Tauri 2 IPC to the Rust Tokio core (Command Dispatcher, Orchestrator and Advisor, Local MCP and vokia-cli, Guardrails, Git and Runtime), driving external BYO AI CLIs, local SQLite with FTS5 and bi-temporal memory graph, and isolated git worktrees, PTY terminals and pluggable voice transcription](docs/assets/vokia-architecture.svg)

<details>
<summary>Module breakdown</summary>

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

</details>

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

# Local desktop bundles (Windows NSIS: target/release/bundle/nsis; Linux: target/release/bundle/{deb,appimage})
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
3. The [release workflow](.github/workflows/release.yml) creates a draft release, builds `vokia-cli` on Windows and Linux (Ubuntu 22.04), bundles and signs the Windows NSIS installer (`.exe`) and Linux packages (`.deb`, `.AppImage`), and publishes a unified `latest.json`.
4. Publish the release on GitHub (`latest`) so existing installations receive the update.

---

## Documentation

- [Product Vision (`docs/vokia-visao-de-produto.md`)](docs/vokia-visao-de-produto.md)
- [Roadmap (`docs/roadmap.md`)](docs/roadmap.md)
- [Design System (`docs/design-system.html`)](docs/design-system.html)

---

## License

**All Rights Reserved.** Vokia is **proprietary, source-available software** — not open source. Forking, redistributing, commercializing, or creating derivative works/products from this codebase is strictly prohibited without prior written permission. See [LICENSE](LICENSE) for the full terms.
