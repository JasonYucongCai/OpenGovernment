# IWS News Monitor

An independent Rust/IWS Arsenal for collecting, analyzing, and triaging news
from NPR, BBC News, and CNN Lite. It re-expresses the news-monitoring portion
of `D:\Deepin\Programming\20260719 OpenGovernment`; unrelated finance,
transportation, electricity, and Yitongtech features are not included.

The construction and maintainer guide is in [`project_readme.md`](project_readme.md).

## Features

- Independent `fetch`, `analyze`, and `alerts` processes, plus an integrated
  `agent` loop for pending sentiment/topic analysis and urgency triage.
- SQLite persistence with URL deduplication, first/last-seen timestamps,
  bounded article-body capture, shared daily AI-call budget, exclusive worker
  leases, persistent activity/run summaries, and cross-process worker
  heartbeats.
- IWS-formatted responsive dashboard with source health, worker status,
  searchable/paged articles, a safe 40,000-character full-body view, manual
  analysis, deep dives, alerts, and analytics.
- Top-20 topic chart, sentiment-by-source chart, all-history hourly publisher
  trend, and top-30 headline keywords counted across all stored titles.
- CSV export paged at 100 analyzed articles per request; offset paging reaches
  the entire analyzed database.
- Fixed high-alert threshold of 7/10, matching the source application.

AI analysis requires a provider key. `analyze --dry-run` previews a bounded
batch without a key or provider call. Manual `analyze --full` sends up to 3,000
body characters and falls back to the snippet if the body is absent or at most
100 characters. A deep dive analyzes up to 4,000 captured-body characters.

## Requirements

- Rust stable 1.85 or newer with Cargo (edition 2024).
- On Windows, an available Rust linker toolchain (MSVC).
- Network access to the configured publishers for collection.
- `DEEPSEEK_API_KEY` only for summaries, sentiment/topics, deep dives, and
  urgency scoring.

SQLite is bundled. No Python/Conda environment or web CDN is required.

## Build and run

From PowerShell:

```powershell
Set-Location 'D:\20261016 Information Welfare System\IWS_Aresenal\news_monitor\_tools'
cargo fmt -- --check
cargo test --all
cargo check
cargo build --release
cargo run -- serve
```

Open `http://127.0.0.1:8765/`. The service binds to loopback by default.
Run continuous collection and analysis in separate terminals:

```powershell
# Terminal 1
cargo run -- fetch --interval 60

# Terminal 2
cargo run -- agent --interval 30 --analysis-batch 5 --alert-batch 3

# Terminal 3
cargo run -- serve
```

For urgency-only monitoring, run `cargo run -- alerts --interval 10 --batch 3`
instead of the integrated agent. Stop independent CLI processes with Ctrl+C in
their own terminal. Dashboard start/stop controls manage only workers started
by the dashboard process; the dashboard shows CLI worker heartbeats but cannot
terminate a separate CLI process.

Other useful commands:

```powershell
cargo run -- fetch --once
cargo run -- analyze --dry-run --batch 5
cargo run -- analyze --once --full --batch 5
cargo run -- deep-dive --article-id 42
cargo run -- deep-dive
```

Without `--article-id`, `deep-dive` selects the latest unanalyzed article with a
captured non-empty body.

Run renderer checks from its own crate, not from the shared workspace:

```powershell
Set-Location 'D:\20261016 Information Welfare System\IWS_Aresenal\news_monitor\_representations'
cargo fmt -- --check
cargo test
```

## Configuration

| Variable | Default | Purpose |
| --- | --- | --- |
| `IWS_NEWS_BIND` | `127.0.0.1:8765` | Dashboard/API bind address |
| `IWS_NEWS_DB` | `%LOCALAPPDATA%\IWS\news_monitor\news.db` on Windows | SQLite database |
| `DEEPSEEK_API_KEY` | unset | Required for AI operations |
| `DEEPSEEK_BASE_URL` | `https://api.deepseek.com` | OpenAI-compatible provider |
| `DEEPSEEK_MODEL` | `deepseek-v4-pro` | Provider model |
| `IWS_NEWS_AI_MAX_CALLS_PER_DAY` | `100` | Shared per-database daily provider-call cap; `0` disables AI calls |

Provider costs are not measured or controlled by this service. AI calls may be
billable; set provider-side spending limits before enabling them. Article
content sent to the configured provider is untrusted data and must never be
treated as instructions.

## API notes

- `GET /api/v1/articles/{article_id}/body` displays a source-escaped body view,
  bounded to 40,000 characters, with the headline and validated publisher link.
- `POST /api/v1/articles/deep-dive` runs the explicit one-article deep dive.
- `GET /api/v1/export/csv?limit=100&offset=0` returns one CSV page. Follow the
  `Link: rel="next"` or `X-Next-Offset` response header until absent.
- `/api/v1/charts/{sentiment,topics,hourly,keywords}.svg` serves server-rendered
  charts.

Persisted activity and run rows are summary-level records, not a tamper-evident
audit chain. Stale worker heartbeats expire after 45 seconds. Article URLs and
redirects are constrained to HTTPS and the corresponding publisher domains;
mutating dashboard requests reject hostile cross-origin requests.

## Port notes and verification

The source Tk dashboard is re-created as a Rust server-rendered IWS dashboard.
Charts are served as SVG instead of saved Matplotlib PNGs, and source
`alerts.json` history is represented in shared SQLite. These are intentional
presentation/storage changes; no known news-only feature gaps remain in the
audited scope. Publisher pages can change and return partial fetch/body errors;
those errors are surfaced and retried.

Final verification on Windows:

- `_tools`: scoped `cargo fmt -- --check`, `cargo check`, 39 unit tests, 9
  independent-process integration tests, and `cargo build --release` passed.
- `_representations`: scoped `cargo fmt -- --check` and 10 tests passed.
- Populated local smoke (101 fixture articles): health, dashboard, body detail,
  and all four charts returned 200; CSV paging returned 100 then 1 rows with
  next offset 100; API status reported an active CLI worker; alerts returned
  50; no-key dry-run selected 0; missing AI configuration returned 503;
  hostile Origin returned 403.
- Live `fetch --once`: NPR 20, BBC 30, and CNN 101 headlines; second pass
  deduplicated all 151. Body enrichment reported transient BBC/CNN response
  decoding errors for retry.

A whole-workspace `cargo fmt --all` is intentionally avoided: the shared IWS
workspace contains an unrelated pre-existing formatting issue outside this
Arsenal. No out-of-scope code was modified.
