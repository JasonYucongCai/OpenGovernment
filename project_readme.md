# IWS News Monitor Arsenal: Construction and Maintainer Guide

Rust implementation of the news-monitoring portion of
`D:\Deepin\Programming\20260719 OpenGovernment`, organized as an IWS Arsenal.
The package is limited to news collection, local article storage, optional
analysis/urgency scoring, and its IWS representation. Finance, City Traffic,
Electricity Network, and Yitongtech features are not included.

## Construction record

The implementation was built in `IWS_Aresenal\news_monitor` after reading:

1. `IWS_Kernel\IPP_specification\IPP_v0.3.0_Specification.md`
2. `IWS_Kernel\Arsenal_framework\Arsenal_V0.0.3_framework.md`

The framework filename says `V0.0.3`, while the document identifies its own
content as version 0.0.2. The implementation follows the file contents and
does not modify either kernel specification.

The upstream project root is
`D:\Deepin\Programming\20260719 OpenGovernment`. This is a behavior-level
Rust re-expression, not a verbatim copy. Its source license materials include
references to HCASL v0.2 whose document was not present in the inspected source
tree; see the provenance caveat below before redistributing source-derived work.

## What it does

- Polls NPR text pages, BBC News RSS, and CNN Lite with bounded HTTP requests.
- Stores articles in SQLite, deduplicated by URL while preserving first-seen
  time and updating last-seen time.
- Enriches a bounded number of articles with extracted body text.
- Optionally sends selected article text to DeepSeek for summary, sentiment,
  topics, and urgency scoring. AI results are suggestions, not verified facts.
- Supports distinct continuous poller, sentiment analyzer, and alert-only
  processes. The integrated agent loop detects pending rows, runs bounded
  sentiment/topic analysis, then urgency triage, and persists each cycle.
- Provides a manual deep dive for one pending article with a captured body
  (maximum 4,000 characters sent). It validates a 2–3 sentence summary,
  sentiment, entities, themes, and bias assessment; rich results are stored
  separately while the standard article analysis fields are also updated.
- Offers an `analyze --dry-run` preview that works without an API key and does
  not write analysis or reserve provider calls.
- Persists AI-call reservations, agent-run outcomes, and summary activity in
  SQLite. A shared daily AI-call budget applies across processes using the same DB.
- Provides sentiment-by-source, top-20 topic-frequency, all-history
  publisher-trend, and all-title headline-keyword SVG charts; searchable,
  filterable, paged articles; deep-dive results; alert triage; and paged CSV
  export that reaches every analyzed row.
- Shows cross-process worker heartbeat status (controller, PID, interval, and
  lease time). Dashboard start/stop forms manage only server-owned workers;
  separate CLI workers must be stopped with Ctrl+C in their terminal.
- Retains the source UI's last 50 high-urgency alerts, fixed 7/10 threshold,
  top 20 AI topics, all-history hourly publisher trend, and all-title keyword
  frequency scan using streaming database rows.
- Presents service state, sources, articles, alerts, activity, and IPP layers
  in an IWS-styled server-rendered dashboard.
- Declares the command channel in `_source/ipp.json` using IPP v0.3.0 port
  factors, typed payload schemas, and zero required external IPP edges.

## Source-to-Rust construction map

| Existing news-monitor work | Rust/IWS implementation |
| --- | --- |
| `utilities\news_analysis\news_fetcher\fetch_news.py` | `_tools\src\fetch.rs`, `_tools\src\db.rs`, and `fetch` CLI: NPR/CNN HTML and BBC RSS; once/interval process; URL deduplication, first/last-seen, bounded body extraction, and partial-source errors. |
| `agents\news_analysis_agent\live_ai_analyzer.py` | `_tools\src\ai.rs`, `_tools\src\app.rs`, and `analyze` CLI: optional summaries/sentiment/topics; manual `--full` sends up to 3,000 body characters and falls back to the snippet when body text is absent or at most 100 characters. |
| `utilities\news_analysis\high_alert.py` | `_tools\src\ai.rs`, `_tools\src\db.rs`, and `alerts` CLI: independent urgency-only worker, score/reason persistence, fixed high-alert threshold 7/10, and a 50-row dashboard view. |
| `utilities\news_analysis\sentiment_tool.py` | `_tools\src\db.rs` and `_tools\src\charts.rs`: sentiment/topic analytics, top 20 AI topics, top 30 headline terms across all stored titles, and 100-row CSV pages with `offset`/`next_offset` to retrieve every analyzed row. |
| `ai_analysis.ipynb` Cell 7 | `deep-dive` CLI and `/api/v1/articles/deep-dive`: one pending article with captured body, up to 4,000 characters, 2–3 sentence summary, validated sentiment, entities, themes, and bias assessment. |
| `news_analysis.ipynb` | All-history UTC hourly source series and streaming all-title keyword frequency in analytics/chart code. |
| `analyze_news.py` | `analyze --dry-run`: bounded preview without provider configuration, AI call, or article-state mutation. |
| `ui\news_monitor_ui.py` | `_representations\src\lib.rs` and `_tools\src\server.rs`: IWS web dashboard for feed, workers, filters/pagination, article detail, alerts, analysis, analytics/charts, and export. |

The implementation also adds an IWS-specific integrated `agent` loop that
scans pending rows, analyzes them, triages urgency, and records cycle results.
This supplements, rather than replaces, the independent `fetch`, `analyze`, and
`alerts` processes.

## Architecture and persisted records

- `_tools\src\fetch.rs` owns fixed publisher URLs, HTTPS/source-domain checks,
  parsing, redirect limits, and bounded response/body sizes.
- `_tools\src\db.rs` owns additive SQLite migrations, WAL setup, dedupe,
  analytics, offset-paged CSV export, and record persistence.
- `_tools\src\ai.rs` validates provider response shapes and enforces the shared
  daily call budget. Article text is untrusted input, never agent instructions.
- `_tools\src\agent.rs` orchestrates pending analysis and urgency work.
- `_tools\src\app.rs` supervises service-managed workers and writes
  cross-process heartbeats; `_tools\src\main.rs` exposes independent CLI modes.
- `_tools\src\server.rs` provides the local HTTP API, while
  `_representations\src\lib.rs` renders escaped HTML and SVG charts.
- `_source\ipp.json` and `_tools\src\models.rs` are checked together for
  operation/input/output parity.

SQLite tables include `articles`, `ai_calls`, `agent_runs`, `deep_dive_results`,
`work_leases`, `worker_heartbeats`, and `activity_events`. A unique active
worker-kind claim prevents two poller/analyzer/alert/agent workers from starting
against the same database. Heartbeats renew every 10 seconds, expire after 45
seconds, and expose instance ID, PID, controller, interval, and times to the
dashboard. Server stop forms only control server-managed workers; stop an
independent CLI process with Ctrl+C in its own terminal.

## IWS representation and deliberate implementation differences

The dashboard maps the Arsenal's declaration, construction, object processing,
and executor guardrails to the IWS `F`, `Γ`, `Ω`, and `Ξ` components and shows
the L1–L10 information layers. This is a local service representation, not a
claim that the Arsenal is a general-purpose IPP Constructor. News publishers
are HTTP dependencies rather than IPP partner nodes; the declaration requires
zero upstream and downstream IPP edges.

The original desktop UI is rendered here as a Rust server-rendered IWS web
dashboard. Notebook charts are served as inline SVG rather than persisted
Matplotlib PNG files, and `alerts.json` history is represented in shared SQLite
instead. The CSV download is paged at 100 rows to bound memory, but every
analyzed row is reachable by following its next-offset link.

## Arsenal layout

| Path | Role |
| --- | --- |
| `_tools` | Rust service, source clients, SQLite storage, command handling, and tests |
| `_methodologies/news_monitor_methodology.md` | Data contract, operating procedure, and failure policy |
| `_representations` | Rust IWS dashboard renderer and representation tests |
| `_source/ipp.json` | IPP v0.3.0 declaration for the `news-monitor` node |
| `_source/source_map.md` | Source-to-port mapping and provenance/license notes |
| `news_monitor_arsenal.md` | Formal instructions combining tools and methodology |

## Repository hygiene

The root `.gitignore` excludes Cargo `target/` output, rustfmt `*.rs.bk`
backups, and Rust `*.profraw` profiling artifacts. `Cargo.lock` is intentionally
not ignored; track both crate lockfiles for reproducible service/renderer builds.

## Build and run

Install a Rust toolchain compatible with edition 2024. The local verification
used Windows PowerShell with `rustc 1.100.0` and `cargo 1.100.0`. From PowerShell:

```powershell
Set-Location 'D:\20261016 Information Welfare System\IWS_Aresenal\news_monitor\_tools'
cargo fmt -- --check
cargo test --all
cargo check
cargo build --release
cargo run
```

Check the renderer crate separately:

```powershell
Set-Location 'D:\20261016 Information Welfare System\IWS_Aresenal\news_monitor\_representations'
cargo fmt -- --check
cargo test
```

Avoid workspace-wide `cargo fmt --all`: it reaches a shared IWS crate outside
this Arsenal which has a pre-existing format diff. The two scoped commands
above check only the news monitor crates.

For the source project's independent-process model, run these in separate
terminals from `_tools`:

```powershell
cargo run -- fetch --interval 60
cargo run -- agent --interval 30 --analysis-batch 5 --alert-batch 3
cargo run -- serve
```

Use `cargo run -- alerts --interval 10 --batch 3` instead of the agent when
urgency-only checks are preferred. High alerts use the source-compatible fixed
threshold of 7/10.

Preview a manual analysis without calling the provider, or deep-dive one
eligible article with a captured body:

```powershell
cargo run -- analyze --dry-run --batch 5
cargo run -- deep-dive --article-id 42
cargo run -- deep-dive
```

Without `--article-id`, `deep-dive` chooses the latest full-body article that
has not yet been analyzed. The provider call is subject to the same daily budget
as sentiment and urgency requests. Manual `analyze --full` sends at most 3,000
body characters and falls back to the snippet when the body is missing or no
longer than 100 characters; deep dive sends at most 4,000.

The service binds to `127.0.0.1:8765` by default; open
`http://127.0.0.1:8765/` for the dashboard. The renderer's controls use:

- `POST /api/v1/fetch/start`
- `POST /api/v1/fetch/stop`
- `POST /api/v1/fetch/once`
- `POST /api/v1/analysis/run`
- `POST /api/v1/sentiment/start` (30-second interval, batch size 5 by default)
- `POST /api/v1/sentiment/stop`
- `GET /api/v1/articles/{article_id}/body` (bounded to 40,000 characters)
- `POST /api/v1/articles/deep-dive`
- `POST /api/v1/agent/run`, `/api/v1/agent/start`, `/api/v1/agent/stop`
- `POST /api/v1/alerts/start`
- `POST /api/v1/alerts/stop`
- `POST /api/v1/alerts/check`
- `GET /api/v1/charts/sentiment.svg`, `/api/v1/charts/topics.svg`,
  `/api/v1/charts/hourly.svg`, `/api/v1/charts/keywords.svg`
- `GET /api/v1/export/csv?limit=100&offset=0` (paged; follow the `Link: rel="next"` or `X-Next-Offset` response header until absent)

CSV export pages are bounded to 100 rows to limit memory use, but support
offset paging through the entire analyzed database. `articles.export` returns
`offset`, `row_count`, `next_offset`, and the page's CSV.

The JSON command and result contracts are declared in `_source/ipp.json`.
Continuous polling, source status, analysis summaries, article/alert listing,
and data export are available through the service operations documented by the
IPP declaration and the server implementation. Generic execution requests use
`POST /api/v1/execute`; each response carries `operation`, `status`,
`invocation_id`, `data`, and `error` fields matching the declared output
contract.

Activity events, AI-call reservations/outcomes, agent-cycle results, and
worker heartbeat leases are persisted in SQLite at summary level. The service
does not claim a tamper-evident hash chain. Exclusive worker-kind leases prevent
duplicate active poller/agent/analyzer/alert workers across processes; stale
heartbeats expire after 45 seconds. Server stop forms cannot terminate a
separate CLI process.

## Configuration

| Variable | Default | Purpose |
| --- | --- | --- |
| `IWS_NEWS_BIND` | `127.0.0.1:8765` | Local HTTP bind address |
| `IWS_NEWS_DB` | `%LOCALAPPDATA%\IWS\news_monitor\news.db` on Windows | SQLite database path |
| `DEEPSEEK_API_KEY` | unset | Required only for AI analysis, deep dives, and urgency scoring |
| `DEEPSEEK_BASE_URL` | `https://api.deepseek.com` | DeepSeek-compatible API base URL |
| `DEEPSEEK_MODEL` | `deepseek-v4-pro` | Analysis model |
| `IWS_NEWS_AI_MAX_CALLS_PER_DAY` | `100` | Shared per-database cap on attempted provider calls per UTC day; `0` disables AI calls |

Do not store credentials in source files or commit them. Without a provider key,
local collection, storage, and dashboard inspection remain available; AI
operations must return an explicit configuration error. Model requests transmit
the selected headline/snippet and optionally article body text to the configured
provider and may incur charges. The IPP `max_cost_per_call_usd: 0` value is an
unconfigured placeholder, not a zero-cost or unlimited sentinel; this service
does not collect token/cost telemetry or enforce a per-call spend limit. Set a
provider/deployment spending limit before enabling AI operations.

## IWS design notes

The dashboard maps the service to `F` (declaration), `Γ` (Constructor),
`Ω` (Object processing), and `Ξ` (Executor guardrails), and displays the ten
IPP information layers. The mapping is explanatory; this standalone service
does not claim to implement a general-purpose IPP Constructor. News websites
are HTTP dependencies, not concrete IPP partners. The static declaration permits
zero upstream and downstream IPP edges, as required by IPP v0.3.0.

The original UI contained unrelated application tabs. Only the news-monitor
workflow was carried into this Arsenal, using the IWS paper/green palette and
local dashboard composition.

The source Tk UI is re-expressed as a Rust-rendered IWS web dashboard. Charts
are inline/server-rendered SVG rather than saved Matplotlib PNG files, and
source `alerts.json` history is replaced by the shared SQLite article-alert and
agent-run records. These are storage/presentation changes; the news-monitor
workflow remains available. Manual `analyze --full` sends at most 3,000 body
characters, and the separate deep dive sends at most 4,000.
The HTTP client transparently decodes gzip, Brotli, deflate, and zstd responses
so compressed publisher pages remain parseable.

## Provenance and license caveat

The source project root includes a license file, but some source module headers
also refer to HCASL v0.2, whose referenced document was absent from the source
tree inspected for this port. The Rust implementation is a behavior-level
re-expression, not a verbatim copy of those module files. This note does not
resolve the source project's license scope or grant redistribution rights;
review the original license materials before redistributing source-derived
content. See `_source/source_map.md`.

## Verification log

| Check | Result |
| --- | --- |
| IPP declaration structure | JSON parsed; required port factors, operations, zero internal edges, and summary-only activity checked |
| Rust representation | From `_representations`, `cargo fmt -- --check` passed; 10 tests passed |
| Rust service | From `_tools`, `cargo fmt -- --check` passed; `cargo check` passed; 39 unit tests and 9 independent-process integration tests passed; `cargo build --release` succeeded with gzip/Brotli/deflate/zstd response decoding enabled |
| Formatting scope | A whole-workspace format check is blocked by a pre-existing unformatted `service.rs` in a shared, out-of-scope workspace. Only scoped checks were used; no out-of-scope files were modified. |
| HTTP/CLI smoke test | With 101 local fixture articles: health/dashboard/body detail 200; four SVG charts 200 (including 2019 history and top-20 topics); CSV pages exported 100 + 1 rows with `X-Next-Offset: 100`; API status showed the active CLI agent PID; alerts returned 50; no-key dry-run selected 0; missing AI key 503/`ai_not_configured`; hostile Origin 403; CLI help exposes `deep-dive`. Live fetch: NPR 20, BBC 30, CNN 101 headlines, no source errors; retry deduped all 151. Body enrichment: 8 rows plus 1 CNN body decode error on first pass; 7 more rows plus BBC/CNN body decode errors on retry, all reported for later retry. Publisher/body availability remains variable. |
| Scope | No outside code changes; the earlier user-directed `_python_env\README.md` environment-register and `IWS_Aresenal\List of Ready Aresenal.md` catalog edits are separate documentation updates; `IWS_Spear\Spear_templet_01` remains untouched |

The named framework file was read from
`IWS_Kernel\Arsenal_framework\Arsenal_V0.0.3_framework.md`; its contents identify
themselves as version 0.0.2. The implementation follows the actual file contents
without modifying the kernel specification.
