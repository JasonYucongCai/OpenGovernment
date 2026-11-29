# IWS News Monitor Rust Tool

This folder is the directly runnable Rust tool for the IWS news-monitor
arsenal. The backend and command contract are implemented in Rust; the adjacent
`_representations` crate renders the IWS dashboard.

## Requirements

- Rust stable 1.85 or newer with Cargo (edition 2024).
- Windows PowerShell for the commands below.
- A working Windows Rust linker toolchain. SQLite is bundled through the Rust
  dependency, so no separate SQLite installation or Python/Conda environment is
  required.
- Network access to NPR, BBC, and CNN for polling. Set a DeepSeek API key only
  if you want AI summaries, sentiment, topics, or urgency scoring.

The shared environment register at `..\..\_python_env\README.md` records this
Arsenal's Python/Conda status and setup requirements.

## Build and run

Run these commands from this folder:

```powershell
cargo fmt -- --check
cargo test
cargo build
cargo run -- serve
```

Check the renderer separately from `_representations` with
`cargo fmt -- --check` and `cargo test`. Avoid workspace-wide `cargo fmt --all`:
the shared IWS workspace contains an unrelated formatting issue outside this
Arsenal.

`cargo run` with no subcommand also starts the dashboard. Open
`http://127.0.0.1:8765/`. The service binds to loopback by default; changing
`IWS_NEWS_BIND` can expose the service to other machines and should be done only
when that is intended.

CLI operations:

```powershell
cargo run -- fetch --once
cargo run -- fetch --interval 60
cargo run -- analyze --once --batch 5
cargo run -- analyze --dry-run --batch 5
cargo run -- analyze --interval 30 --batch 5
cargo run -- alerts --once --batch 3
cargo run -- alerts --interval 10 --batch 3
cargo run -- agent --once --analysis-batch 5 --alert-batch 3
cargo run -- agent --interval 30 --analysis-batch 5 --alert-batch 3
cargo run -- deep-dive --article-id 42
cargo run -- deep-dive
cargo run -- stats
cargo run -- sources
```

`analyze --dry-run` previews a bounded pending batch without requiring a
provider key, making an AI request, or changing article analysis state.
`analyze --full --once` sends up to 3,000 captured-body characters per selected
article, falling back to the snippet if the body is missing or shorter than 101
characters.
`deep-dive --article-id N` examines an eligible captured-body article; omitting
the ID selects the latest unanalyzed article with a non-empty captured body.
Deep-dive results are persisted separately and also update the article's normal
summary, sentiment, themes/topics, and analyzed timestamp.

For independent monitoring, run separate terminals from `_tools`:

1. `cargo run -- fetch --interval 60` — continuous source polling.
2. `cargo run -- agent --interval 30` — integrated pending-analysis and urgency loop.
3. `cargo run -- serve` — dashboard and local command API.

Run `cargo run -- alerts --interval 10 --batch 3` instead of the integrated
agent when only urgency triage is wanted. High urgency is fixed at 7/10, matching
the source UI. SQLite worker leases prevent duplicate active worker kinds
across separate processes; the dashboard reads process heartbeats but can only
stop workers it started itself. Stop an independent CLI worker with Ctrl+C in
its terminal. Heartbeats expire after 45 seconds if a process disappears.
SQLite work leases prevent sentiment/alert work from being duplicated if
processes overlap; the shared daily AI-call budget applies across all processes
using the same database.

The JSON command API is `POST /api/v1/execute` and accepts the operation names
listed in `..\_source\ipp.json`. Dashboard controls post to the same guarded
Executor operations: fetch start/stop/once, alert start/stop/check, and manual
sentiment analysis. Continuous sentiment analysis defaults to a 30-second
interval and a five-article batch; it is controlled by
`POST /api/v1/sentiment/start` and `POST /api/v1/sentiment/stop`.
`GET /api/v1/articles/{article_id}/body` displays captured text bounded to
40,000 characters and escaped for HTML. The per-article deep-dive form uses
`POST /api/v1/articles/deep-dive`; the JSON operation is `deep_dive.run`.

CSV export is paged at 100 analyzed rows per request so memory use stays
bounded while every row remains exportable. Use
`GET /api/v1/export/csv?limit=100&offset=0`, then follow its `Link: rel="next"`
or `X-Next-Offset` response header until absent. The `articles.export` operation
accepts the same `limit`, `offset`, and optional source filter and returns
`next_offset`. The sentiment/topic and keyword charts show top 20 AI topics and top 30
headline terms; hourly source trends include all stored history, and keyword
counts stream across every stored title.
Every admitted JSON command returns the declared IPP envelope with
`operation`, `status`, `invocation_id`, `data`, and `error`; errors are typed
and never represented as a successful payload.

## Configuration

| Variable | Default | Purpose |
| --- | --- | --- |
| `IWS_NEWS_BIND` | `127.0.0.1:8765` | Local HTTP bind address |
| `IWS_NEWS_DB` | `%LOCALAPPDATA%\IWS\news_monitor\news.db` on Windows | SQLite database location |
| `DEEPSEEK_API_KEY` | unset | Required for AI analysis, deep dives, and urgency scoring |
| `DEEPSEEK_BASE_URL` | `https://api.deepseek.com` | OpenAI-compatible provider base URL |
| `DEEPSEEK_MODEL` | `deepseek-v4-pro` | Provider model name |
| `IWS_NEWS_AI_MAX_CALLS_PER_DAY` | `100` | Shared per-database cap on attempted provider calls per UTC day; `0` disables AI calls |

No API key is returned by the service or written to the database. Article text
sent for analysis is transmitted to the configured provider. When no key is
configured, collection and local database access remain available, and AI
operations return an explicit configuration error. The service does not receive
standardized provider cost telemetry or enforce a monetary budget; provider
charges, if any, remain the operator's responsibility.

## Data and IPP boundary

The service migrates the source article schema to include first/last-seen,
body, analysis, and alert fields. URL uniqueness provides deduplication.
Dashboard activity, agent-cycle results, AI-call status, and rich deep-dive
records are persisted in SQLite. Operational log lines are written to stderr;
CLI JSON results remain on stdout. This is summary-level evidence, not a
tamper-proof hash chain. The daily request cap prevents unlimited call loops
across separate processes, but provider dollar costs are not metered and remain
the operator's responsibility. The hourly chart groups UTC capture timestamps
by publisher across all stored history; keyword analysis streams all titles,
counts ASCII words of four or more letters after filtering the source stopwords,
and returns the top 30 terms.

Source URLs are fixed to the three configured publishers. Article links and
redirects are checked against HTTPS and the corresponding publisher domain;
arbitrary URL fetching is not exposed. The web UI validates same-origin
actions and does not enable CORS.

