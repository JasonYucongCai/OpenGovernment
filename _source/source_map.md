# Source Map and Port Notes

## Source work

Origin: `D:\Deepin\Programming\20260719 OpenGovernment`

| OpenGovernment source | Ported behavior |
| --- | --- |
| `utilities\news_analysis\news_fetcher\fetch_news.py` | Independent Rust `fetch` process with once/interval modes, graceful stop, parallel NPR/CNN HTML and BBC RSS collection, HTTPS/source-domain validation, URL deduplication, first/last-seen timestamps, bounded body extraction, and per-source errors |
| `agents\news_analysis_agent\live_ai_analyzer.py` | Separate Rust `analyze` worker and optional `/api/v1/sentiment` worker; bounded DeepSeek summaries, sentiment, and topic extraction for pending articles. `analyze --full` sends up to 3,000 captured-body characters when a body exceeds 100 characters, otherwise it falls back to the snippet. |
| `utilities\news_analysis\high_alert.py` | Independent Rust `alerts` process; urgency-only batch checks, default 10-second interval, batch size 3, fixed threshold 7, and persisted article alerts |
| `utilities\news_analysis\sentiment_tool.py` | Manual filtered/bounded batch analysis (source and body options), sentiment-by-source and top-20 topic SVG charts, and paged CSV export covering all analyzed rows |
| `ui\news_monitor_ui.py` | News-only workflow re-expressed as the IWS dashboard, including source health, cross-process worker status, server-managed control/CLI stop guidance, filters/pagination, full-body article details, last-50 alert triage, agent ledger, activity, analytics, and charts |
| `ai_analysis.ipynb` Cell 7 | Manual deep dive of one pending full-body article (up to 4,000 characters), with 2–3 sentence summary, validated sentiment, entities, 2–5 themes, and text-grounded bias assessment |
| `news_analysis.ipynb` | All-history UTC hourly article counts by publisher and top-30 headline keyword frequency over all titles using ASCII words of at least four letters and the notebook stopword set |
| `analyze_news.py` | `cargo run -- analyze --dry-run` previews a bounded pending batch without provider access or article/AI-call mutation |
| `README.md` | Source feature map, three-source data flow, and legacy database fields |

## Rust/IWS extensions and integration decisions

The original source separates the poller, live analyzer, alert checker, and
dashboard. Their Rust CLI equivalents are independent OS processes:
`fetch`, `analyze`, and `alerts`. The IWS-specific `agent` command adds a bounded
integrated loop that notices pending database rows, analyzes them, then checks
urgency; it persists each cycle result. Run `fetch`, `agent`, and `serve` in
separate terminals against the same SQLite database for autonomous collection
and analysis. Use `alerts` instead of `agent` for urgency-only operation.

SQLite WAL, transactional daily AI-call reservations, persistent work leases,
`agent_runs`, `ai_calls`, and `activity_events` support multi-process operation.
The activity and run records are summary-level operational evidence, not a
tamper-evident audit chain. `IWS_NEWS_AI_MAX_CALLS_PER_DAY` defaults to 100
attempted provider calls per UTC day across processes sharing the database;
zero disables AI calls. Provider dollar cost is not measured or enforced.

Deep-dive results are persisted separately in `deep_dive_results` and also
update the article's normal `ai_summary`, `ai_sentiment`, `ai_topics`, and
`ai_analyzed_at` fields. The operation only selects an article with a captured,
non-empty body that is still pending analysis, preventing normal agent loops
from analyzing the same article again. Deep-dive uses the shared `sentiment`
lease and the same daily provider-call budget. Hourly trends group UTC
`first_seen_at` values by hour and publisher across all stored history; title
keywords stream across every headline, use ASCII `[a-z]{4,}` terms, filter the
source stopwords, and return the top 30.

The source-compatible keyword stopwords are: `about`, `after`, `also`, `am`,
`and`, `are`, `as`, `at`, `back`, `been`, `being`, `but`, `by`, `can`, `could`,
`does`, `down`, `first`, `for`, `from`, `had`, `has`, `have`, `he`, `her`,
`his`, `how`, `into`, `just`, `may`, `more`, `most`, `new`, `no`, `not`, `on`,
`one`, `out`, `over`, `said`, `says`, `she`, `than`, `that`, `the`, `their`,
`them`, `then`, `there`, `these`, `they`, `this`, `those`, `three`, `through`,
`two`, `up`, `us`, `was`, `we`, `were`, `what`, `when`, `where`, `which`,
`while`, `who`, `why`, `will`, `with`, `would`, `you`, `your`.

The HTML dashboard's article context remains a short excerpt, with a separate
escaped `GET /api/v1/articles/{article_id}/body` page capped at 40,000
characters for full-body review. Manual full-body sentiment analysis sends at
most 3,000 characters; the deep dive sends at most 4,000. CSV export uses 100
rows per page plus an offset/next-page contract to cover all analyzed rows
without holding the whole export in memory.

The dashboard is rendered by `_representations/src/lib.rs`; its SVG chart data
comes from the Rust service's current local article database. Provider tool
integration is implemented by `_tools/src/provider.rs` within this Arsenal; no
other IWS Agent files are modified. The `analyze --dry-run` output contains
only bounded context previews and makes no provider request or AI-result write.
Captured body text is separately viewable through the escaped, bounded
`GET /api/v1/articles/{article_id}/body` page. The high-alert threshold is fixed
at 7/10, and run results, persisted metrics, and the 50-row dashboard alert
list use the same threshold.

Finance, City Traffic, Electricity Network, and Yitongtech features are outside
the requested news-monitor scope and are not included.

## Destination map

- `_tools`: Rust service, HTTP/source clients, persistence, command handling,
  analysis, and tests.
- `_representations`: Rust-rendered IWS news-monitor dashboard.
- `_methodologies`: data/process contract and user/agent operating method.
- `_source`: this source map and the IPP v0.3.0 node declaration.
- `news_monitor_arsenal.md`: formal instructions combining the tools and
  methodology.

## Provenance and license note

The OpenGovernment project root contains a license file, while some source
module headers additionally refer to HCASL v0.2; the referenced HCASL document
was not present in the inspected source tree. The Rust implementation is a
behavior-level re-expression rather than a verbatim copy of those module files.
This note does not determine the license of the source project or grant
redistribution rights; resolve the source license scope before redistributing
source-derived material.
