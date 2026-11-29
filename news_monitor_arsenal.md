# News Monitor Arsenal

## Purpose

Use the News Monitor tool to acquire, deduplicate, enrich, and summarize public
news headlines from NPR, BBC, and CNN. The tool provides observations and
prioritization cues; it does not verify claims or replace human judgment.

## Components

- **Tools:** Rust service in `_tools`, plus the IWS dashboard renderer in
  `_representations`.
- **Methodology:** `_methodologies/news_monitor_methodology.md`.
- **Declaration:** `_source/ipp.json` (IPP v0.3.0).
- **Source map:** `_source/source_map.md`.

## Operating instructions

1. Check service status and source state before interpreting an empty dashboard.
2. Use `fetch.once` for a single collection cycle; use the bounded polling
   operation only when continuous monitoring is required. Review per-source
   errors and partial-success state. The independent Rust process is
   `cargo run -- fetch --interval 60`.
3. Use `analyze --dry-run --batch N` to inspect a bounded pending batch without
   an API key, provider call, or analysis write. For a real one-shot analysis,
   use `sentiment.analyze` or `sentiment.start`
   for continuous sentiment/topic work (30 seconds, batch 5 by default).
4. Use `deep_dive.run` or `cargo run -- deep-dive --article-id N` for one
   pending article with a captured body. Omitting the ID in the CLI selects the
   latest eligible article. Deep dives send at most 4,000 body characters,
   persist their entity/theme/bias result separately, and update the standard
   article analysis fields.
5. `agent.run_once` and `agent.start` scan pending rows and orchestrate both
   sentiment analysis and urgency triage; the continuous agent defaults to
   30 seconds, analysis batch 5, and alert batch 3. High urgency is fixed at 7/10.
   The agent stores
   cycle outcomes and stops on a depleted daily AI-call budget.
6. Use the distinct `alerts` process when only urgency triage is wanted:
   `cargo run -- alerts --interval 10 --batch 3`. It persists
   alert scores/reasons in the article database. Do not treat the `alerts.json`
   source artifact as required; SQLite is the shared record in this Arsenal.
7. These CLI processes can run in separate terminals against the same WAL-mode
   database. Use `cargo run -- serve` in another terminal for the dashboard.
   SQLite work leases and `IWS_NEWS_AI_MAX_CALLS_PER_DAY` coordinate concurrent
   sentiment/alert work across processes.
   The dashboard reports worker controller/PID/heartbeat from SQLite, but its
   start/stop controls manage only server-owned workers. Stop CLI workers with
   Ctrl+C in their own terminal.
8. AI commands require a configured DeepSeek key and may incur provider
   charges. The daily request cap is enforced; per-dollar cost is not metered,
   so configure an external provider spending limit before enabling AI.
9. Treat summaries, sentiment, topics, and urgency as model-generated estimates.
   Verify urgent items against source articles and independent primary sources.
10. Keep article URL, publisher, and timestamps with every reported item. Do not
   convert a missing publication date into an inferred date.
11. Do not expose the database, provider key, or service to an untrusted network.
   The service binds to loopback by default; change the bind address only when
   the deployment has an explicit access-control boundary.
12. When a command fails, report its typed error and any known partial results.
   Never describe a timed-out or malformed provider response as a completed
   analysis.
13. Treat persisted activity, AI-call status, and agent-run rows as
   summary-level operational evidence, not a tamper-evident hash chain.
14. The dashboard lists up to 50 recent persisted high alerts using the fixed
   source-compatible threshold of 7/10. Use `GET /api/v1/articles/{id}/body`
   to review up to 40,000 captured-body characters; use paged
   `GET /api/v1/export/csv?limit=100&offset=N` to retrieve all analyzed rows.

## IPP application

The `monitor` channel declares input and output payload schemas and the required
`core_flow`, `accommodation`, and `template.schema` port factors. Its external
upstream/downstream edge minima are zero; news websites are HTTP service
dependencies, not concrete IPP partners. The local service does not claim to
provide a general IPP Constructor or arbitrary topology installation.

## Output

Present the dashboard in the IWS component and L1–L10 representation. When
summarizing a result, distinguish fetched articles, newly inserted articles,
body-enriched articles, analyzed articles, and high-urgency alerts. Link to the
original source and preserve its timestamp whenever available.
