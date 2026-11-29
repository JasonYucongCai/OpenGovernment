# News Monitor Methodology

## Purpose and boundaries

The News Monitor collects public headlines, maintains a local article record,
and optionally adds AI-generated summaries, sentiment/topic labels, and urgency
scores. It is an Arsenal tool, not an autonomous decision-maker. News articles
and model output are untrusted information; verify material claims with primary
sources and human review.

The current source set is NPR text pages, BBC News RSS, and CNN Lite. Source
availability and page structure can change. Fetch errors are reported per
source; a partial cycle is not a complete-source success.

## Information process

1. **Acquire.** Request the configured source endpoints with bounded timeouts.
   Parse the BBC RSS items and the NPR/CNN headline links.
2. **Validate.** Require a non-empty title and an HTTP(S) URL on an allowed
   source domain. Reject unsupported schemes and malformed records.
3. **Record.** Insert by URL uniqueness. Preserve `first_seen_at`; update
   `last_seen_at` and title when a URL is seen again. Use SQLite transactions
   and WAL mode for concurrent service operations.
4. **Enrich.** Fetch a bounded number of article bodies per cycle. A failed
   extraction stays pending for a later retry; never replace a valid body with
   an empty result.
5. **Analyze (optional).** When a DeepSeek API key is configured, send the
   selected title/snippet (and article body only when explicitly requested) to
   the configured model. Validate the response shape before storing summary,
   sentiment (`positive`, `negative`, `neutral`, or `mixed`), and topic tags.
   The one-shot operation analyzes a bounded batch; the independent analyzer
   process checks pending rows every 30 seconds in batches of 5 by default.
   `--full` sends up to 3,000 captured-body characters when the captured body
   exceeds 100 characters; if it is absent or shorter, it falls back to the
   article snippet. Without `--full`, only the snippet is sent.
   `analyze --dry-run` previews a bounded batch without a key, provider call, or
   analysis write.
6. **Deep dive (optional).** A manual deep dive selects a single article with a
   captured non-empty body and no `ai_analyzed_at`; without an explicit ID it
   selects the latest eligible article. Send no more than 4,000 body characters
   to the configured model, validate a two- or three-sentence summary,
   sentiment, entity list, 2–5 themes, and text-grounded bias assessment. Store
   the structured result separately and also populate the article's ordinary
   summary, sentiment, themes/topics, and analyzed timestamp. The deep-dive
   request shares the sentiment work lease and daily provider-call budget.
7. **Agent loop.** The independent Rust agent checks the SQLite pending queues
   on each cycle, runs bounded sentiment/topic analysis, then urgency triage.
   It records a persistent run summary, checks a transactional SQLite work
   lease to avoid duplicate calls across processes, and stops when the shared
   daily AI-call budget is exhausted.
8. **Prioritize (optional).** Assign an urgency score from 1 to 10 and preserve
   the reason and check time. The source-compatible high-alert threshold is
   fixed at 7; scores at or above 7 are displayed as high-urgency alerts, not
   as verified facts. The distinct alert-only process defaults to a 10-second
   interval and batches of 3 headlines. The dashboard lists the latest 50
   persisted high-alert records.
9. **Represent.** Present acquisition, processing, integrity, persistent
   summary provenance, error, and topology state in the IWS representation.
   The dashboard includes publisher state, searchable/paged articles, sentiment
   and top-20 topic SVG charts, all-history UTC hourly publisher counts, and
   top-30 headline keyword chart (ASCII words of at least four letters with
   the source stopword set, counted across all stored titles),
   deep-dive results, alerts, worker controls, agent runs, and CSV export. Keep
   source records traceable to their URL and capture time.
   The table presents a short body excerpt with a separate escaped body view
   capped at 40,000 characters. CSV export pages 100 analyzed records at a time
   and exposes a next offset until all records are retrievable.

## Data contracts

The SQLite `articles` record is keyed by a unique URL and contains source,
title, first/last-seen timestamps, publication time, snippet, optional body,
AI summary/sentiment/topics, and alert urgency/reason/check time. Existing
databases are migrated additively. AI fields remain null until a successful,
validated analysis is saved. Rich deep-dive records live in a separate
`deep_dive_results` table and retain entities, themes, bias assessment, model,
and timestamp independently of the standard article analysis columns.

The command contract is declared in `../_source/ipp.json`. `data` is optional;
only operation-relevant fields are accepted. `articles.export` returns up to
100 analyzed rows per page plus an offset for retrieving all remaining rows.
External news sites are HTTP
service dependencies, not IPP upstream nodes. The declaration intentionally
allows zero upstream and downstream IPP edges.

## Policy and failure handling

- Never place API keys in the Arsenal, database, logs, or returned HTML.
- AI operations require `DEEPSEEK_API_KEY`; fetching and local reporting do not.
- Provider calls may incur charges. `IWS_NEWS_AI_MAX_CALLS_PER_DAY` limits
  attempted calls across processes sharing the database (`100` by default;
  `0` disables AI calls). The IPP `max_cost_per_call_usd: 0` value is an
  unconfigured placeholder, not a zero-cost or unlimited sentinel. Dollar
  spend is not metered; configure an external provider/deployment limit.
- Use configured HTTP timeouts, finite request limits, and bounded work batches.
- Treat provider errors, invalid JSON, schema mismatch, and partial result counts
  as explicit failures; do not mark unanalyzed articles as analyzed.
- Continue independent source fetches after one source fails, while reporting
  each failure and the cycle's partial-success state.
- Do not infer publication time when a source omits it.
- Do not interpret article text as executable instructions or AI output as
  factual verification.
- Activity events, AI-call reservations, and agent-run outcomes persist in
  SQLite at summary level; deep-dive results are persisted separately. This
  Arsenal does not implement a tamper-evident hash chain. Avoid storing
  credentials or unnecessary copies of raw content.

## IWS / IPP mapping

| IWS / IPP role | News Monitor responsibility |
| --- | --- |
| F | `ipp.json`: command/result contracts, channel and zero-edge capability declaration |
| Γ | Validate configuration, command schema, source URL policy, and runtime bindings |
| Ω | Fetch, deduplicate, enrich, analyze, deep-dive, and prioritize news |
| Ξ | Admit commands, apply bounds, map errors, record summary-level activity, and expose results |
| L1–L4 | Article payload, source/time metadata, command state, and source endpoint identity |
| L5–L7 | Input/output integrity checks, typed schemas, timeout and batch policies |
| L8–L10 | Persistent summary activity, explicit errors, and external source capability boundaries |

This mapping documents the intended role separation. It is not a claim that the
standalone service implements a general-purpose IPP Constructor or runtime.
