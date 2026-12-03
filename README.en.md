# KnowTrace · 知迹

[简体中文](README.md) · **English**

KnowTrace is a desktop app for macOS and Windows that helps you find the decisions behind your code. It saves conclusions and verbatim source quotes from Codex or DeepSeek Harness conversations as local Markdown files, organized by project. In a new session, your coding assistant can use the Model Context Protocol (MCP) to look up both the decision and why it was made.

In v0.3.0, KnowTrace highlights **assistant MCP writeback first**: your assistant submits candidate memories before finishing a turn, and KnowTrace validates and adopts them after the turn completes, **reducing extra KnowTrace archive API calls** (the assistant itself still consumes its own model usage during the conversation and submission).

## What's New in v0.3.0

- **Assistant MCP writeback first, automatic fallback archiving.** Codex or DeepSeek Harness can submit the turn’s complete candidate memories via `submit_memory` (or an empty `memories` array when nothing needs archiving). A receipt confirms submission only; once the turn completes and passes verbatim evidence, repository, and target validation, KnowTrace adopts it directly **without calling the KnowTrace archive chat API**. Only when submission is missing or invalid does KnowTrace run automatic fallback archiving via your configured chat API or standalone **Codex CLI**; if standalone CLI is unavailable or fails, KnowTrace falls back to a configured API, and if no API is available either, the turn stays pending. DeepSeek Harness supports MCP integration and is not used as a CLI model backend.
- **Git and folder project modes, plus repository editing.** Group memories by Git repository identity or by configured project root folders (most specific match), with unmatched turns queued as pending association. Switching modes applies to new turns only and does not migrate historical memories. The repository context menu supports **Edit** (updating the name or Git remote URL and syncing linked memories, links, topics, and backups) and **Delete**.
- **Independent online embedding queue and query cache (optional).** Markdown files and SQLite indexes are saved first. When an online embedding service is configured, memory vectors are generated asynchronously in an independent queue without recomputing unchanged content or service configurations, and failed vectors can be retried individually. When local memory embeddings are available, semantic search reuses the persistent query-vector cache first and calls the online embedding API only on a cache miss (so semantic search still works on a cache hit even if the online service is offline); when unconfigured, missing usable memory embeddings, or on request failure, it falls back to local keywords, while exact IDs resolve locally. Standalone CLI does not support embeddings.
- **Topic workbench, topic tasks, and on-demand reading.** Adds a Topic Workbench, user-reviewed assistant topic drafts, evidence and change tracking, a topic organization queue, and bounded project-context previews. When related source memories change, MCP retrieval can attach a pending topic organization task; stale topics are marked pending update and appear as traceable index entries only rather than treating outdated conclusions as current facts.
- **Model services and one-click MCP rules.** Adds built-in AiHubMix support, dynamic model catalog refresh, and an API key guide. MCP setup supports one-click user- or project-scope rule installation for both Codex and DeepSeek Harness, with target path display, managed rule copy, and readback verification on failure. Service status, rule installation, and actual writeback history are displayed separately.
- **Itemized archive usage and UI refinements.** Tracks assistant writebacks, standalone CLI, archive chat API, memory embeddings, query embeddings, and model tests separately (marking unreported usage as unknown), refines graph diamond markers and label collision avoidance, and displays standard Windows drive or UNC paths in the UI.

### Core capabilities

- **Memory priority, forget/restore, and reconciliation.** Set priorities to Core, Important, Normal, or Reference (manual priorities survive automatic archiving), and pause or restore AI retrieval per memory at any time. The workbench shows all memories with local keyword search and **Reconcile Old Memories** to preview superseding candidates with source quotes before applying.
- **File snapshots, memory packages, and notifications.** Referenced design files are snapshotted locally when content changes, shown as diamonds in the star map, and bundled in ZIP exports alongside legacy JSON import support; MCP `read_memory` returns local snapshot paths on demand. Top-bar notifications support **Mark all read** and jump straight to the relevant settings or queue view.

## Download v0.3.0

Upgrading preserves your existing memory library, model settings, theme and appearance settings, and archive progress. [View v0.3.0 release notes](https://github.com/guo-straw/KnowTrace/releases/tag/v0.3.0)

| Platform | Installer |
| --- | --- |
| macOS · Apple silicon (M series) | [Download the ARM64 DMG](https://github.com/guo-straw/KnowTrace/releases/download/v0.3.0/KnowTrace_0.3.0_aarch64.dmg) |
| macOS · Intel | [Download the x64 DMG](https://github.com/guo-straw/KnowTrace/releases/download/v0.3.0/KnowTrace_0.3.0_x64.dmg) |
| Windows · x64 | [Download the installer](https://github.com/guo-straw/KnowTrace/releases/download/v0.3.0/KnowTrace_0.3.0_x64-setup.exe) |

Previous releases: [v0.2.9](https://github.com/guo-straw/KnowTrace/releases/tag/v0.2.9) · [v0.2.8](https://github.com/guo-straw/KnowTrace/releases/tag/v0.2.8) · [v0.2.7](https://github.com/guo-straw/KnowTrace/releases/tag/v0.2.7) · [v0.2.6](https://github.com/guo-straw/KnowTrace/releases/tag/v0.2.6) · [v0.2.5](https://github.com/guo-straw/KnowTrace/releases/tag/v0.2.5)

The macOS builds use ad hoc signing and have not been notarized by Apple. The Windows installer is unsigned.

## Install and upgrade

- **Windows**: Run the downloaded installer and upgrade in your existing install directory. If the wizard prompts for an install mode, keep your existing installation. If it reports that KnowTrace is running, choose **Quit Completely** from the system tray menu first.
- **macOS**: Choose **Quit Completely** from the menu bar icon, open the DMG, drag KnowTrace to **Applications**, and confirm **Replace**.
- **In-app updates**: Check and download releases under **Settings & Connections → App Updates**, then launch the installer or open the disk image from the same page.

## Find the reasoning behind a change

In the sample project, ask “Why did we switch export progress to polling?” The saved decision explains that an older proxy service buffered server-sent events, so the team chose to poll every two seconds and stop when the job finishes or the user leaves the page. Open the memory to read the original quote. [Sample data](scripts/fixtures/graph-seed.json)

- **Archive by issue and preserve manual edits.** When automatic archiving is enabled, KnowTrace captures quote-backed decisions from root turns in your selected Codex and/or DeepSeek Harness sources that start and finish successfully after activation. Follow-ups on the same issue append evidence to the existing memory while protecting manually edited conclusions or proposing suggested updates.
- **Read summaries first, fetch sources on demand.** The desktop workbench searches locally by keyword without calling models. MCP `search_memories` returns up to five summaries by default (5 is the default, not a hard cap, and may attach a pending topic organization task when related topics change); assistants call `list_memory_sections` and `read_memory` on demand for a specific section, single-turn quote, full Markdown, or local snapshot path.
- **Project-aware grouping and cross-project links.** Multi-repo turns are filed to their respective Git repositories or configured project folders, while related decisions across files or projects remain linked in detail views and the memory star map.
- **Explore the star map and manage repositories.** Zoom from 35% to 1600% with adjustable label density. Right-click a repository in the sidebar or settings to edit or delete it; deletion removes links and moves files to the local `.aimemory/trash` folder without modifying your source repository.
- **Smooth browsing and frosted-glass appearance.** Supports smooth wheel scrolling, keyboard navigation over search results, frosted-glass navigation and cards with solid content and tables by default, and Light, Graphite Night, or custom themes under **Settings & Connections → Theme & Appearance**.

## Core workflows

The two diagrams below reflect the primary memory write and MCP retrieval pipelines.

### Memory write and update

<img src="assets/readme/memory-write.en.svg" width="900" alt="KnowTrace 0.3.0 memory write and update flow">

After a turn completes successfully, KnowTrace validates (verbatim quote, repository, and target) and adopts assistant MCP `submit_memory` submissions first, skipping the KnowTrace archive chat API; if writeback is missing or invalid, automatic fallback archiving runs via your configured chat API or standalone Codex CLI (falling back to a configured API if standalone CLI is unavailable or fails, or remaining pending if no API is available).

Adopting an empty `memories` array creates no memories or embeddings; when memories are produced and content needs updating, local Markdown and SQLite indexes are written first, and online embeddings are queued asynchronously only when an online embedding service is also configured.

### MCP memory retrieval and reading

<img src="assets/readme/memory-retrieval.en.svg" width="900" alt="KnowTrace 0.3.0 MCP memory retrieval and reading flow">

`search_memories` queries the local index and returns summaries (up to five by default, not a hard cap), and the assistant calls `list_memory_sections` and `read_memory` on demand for specific sections, single-turn verbatim quotes, or local snapshot paths.

Exact IDs resolve locally. When usable local memory embeddings exist, semantic search reuses the persistent query-vector cache first (remaining available on a cache hit even when the online service is offline) and calls the online embedding API only on a cache miss; if unconfigured, lacking usable memory embeddings, or on request failure, it falls back to local keywords. When related memory changes leave a topic needing updates, retrieval may attach a pending topic organization task, with stale topics surfaced only as traceable index entries.

## Session usage statistics (Codex / DeepSeek Harness)

Open **Archives & Usage → Session Usage** to inspect local Codex and DeepSeek Harness tokens, cache hits, daily trends, usage calendar, and breakdowns by session, model, and project, with source-tagged CSV export. KnowTrace scans `sessions` and `archived_sessions` for Codex and reads Harness V4 framed Zstandard or JSONL logs directly from its data root (default `~/.dsh`, or a `sessions` subdirectory) without modifying original logs and independently of automatic archiving.

Harness accounting follows native model-step records: it separates root sessions from subagents, excludes fork-inherited usage, retains real failures and retries, sums uncached input with cache read and write tokens without double-counting the same step settlement, and never fabricates Codex quota snapshots. Auxiliary requests such as compaction or title generation are outside this log scope, so usage statistics and reference costs **do not equal a complete provider bill**.

Reference costs use bundled [OpenAI API prices](https://developers.openai.com/api/docs/pricing) and [prompt caching rules](https://developers.openai.com/api/docs/guides/prompt-caching) by default, and can be overridden or reset under **Pricing**. Usage without applicable pricing or billing basis is not estimated. Statistics are stored in `codex-usage.sqlite` in the app’s data directory and persist when switching libraries.

## Get started

1. **Choose a library and project**: Open **Settings & Connections → Memory Library & Repositories**, pick a local library folder, and add your project’s Git remote or switch to folder mode to configure project root folders. Select **New Memory** in the workbench to record your first decision.
2. **Connect MCP and install rules**: KnowTrace starts its local MCP server automatically on launch (Streamable HTTP, default `http://127.0.0.1:37241/mcp`). Copy the address from **Settings & Connections → MCP Connection** into your assistant’s MCP config and install user- or project-scope rules in one click for Codex and DeepSeek Harness; if installation fails, copy the managed rule block and run readback verification, or copy the fallback snippet below into your project rules.
3. **Enable automatic archiving and semantic search (optional)**: Configure a chat service (including built-in AiHubMix or a standalone Codex CLI chat backend) and an optional online embedding service under **Model Services**, then select Codex and/or DeepSeek Harness under **Automatic Archiving** and save. Only new root turns that start and finish successfully after activation are archived, with no backfill of historical or subagent turns.
4. **Inspect access and usage**: Use **Memory Access** to review per-session MCP lookups, and **Archives & Usage** to monitor archive queues, itemized call counts, and local session usage.

<details>
<summary>Query rule reference for manual setup or fallback copy</summary>

```md
For each user message, first call search_memories on the KnowTrace MCP server with the current working directory (cwd) and terms relevant to the request.
Read the summaries first. For details, use list_memory_sections to locate the relevant section, then read_memory to fetch that section or its source quote.
Search again when the topic changes. Treat memories as historical context and check them against the current request and source code. Report a failed lookup.
```

</details>

## Data and model services

Manual editing, desktop keyword search, reading, and graph browsing work offline.

- **Archive model service**: When valid assistant MCP `submit_memory` submissions are adopted directly, KnowTrace does not call the archive chat API. KnowTrace sends the turn’s user message, final assistant reply, project and file paths, and candidate memory summaries to your configured chat API or local standalone Codex CLI only when automatic fallback archiving runs; if standalone CLI is unavailable or fails, it falls back to a configured API, and if no API is available either, the turn stays pending.
- **Online embedding service (optional)**: Enabled only when you configure an online embedding service. Indexing a memory sends its title, current conclusion, and tags, skipping recomputation when content and service are unchanged. When usable local memory embeddings exist, semantic search reuses locally cached query vectors first (remaining usable on a cache hit even if the online service is offline) and sends query text to the online embedding API only on a cache miss, falling back to local keyword search when unconfigured, missing usable memory embeddings, or on request failure, while exact IDs resolve locally.

## Run from source

Install Node.js 24, pnpm, Rust stable, and the platform dependencies in the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/). Run these commands from the repository root:

```sh
pnpm install --frozen-lockfile
pnpm desktop
```

## License

KnowTrace code is available under the [MIT License](LICENSE). Most provider icons are by LobeHub and retain their [MIT license and attribution](src/assets/providers/LICENSE). The AiHubMix icon (`src/assets/providers/aihubmix.svg`) comes from AiHubMix’s official website circular SVG mark and is separate from LobeHub.
