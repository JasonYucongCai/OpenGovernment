use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use chrono::{Duration as ChronoDuration, Utc};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use tokio::task;
use uuid::Uuid;

use crate::{
    error::{MonitorError, Result},
    models::{
        AgentRunRecord, AlertAnalysis, AnalyticsSummary, Article, ArticleAnalysis,
        ArticleBodyRecord, ArticleForAnalysis, ArticlePage, ArticleSort, CsvExport, DbStats,
        DeepDiveAnalysis, DeepDiveRecord, HourlySourceCount, IncomingArticle, NamedCount,
        NewsSource, SourceAnalytics, SourceStats, WorkerStatus,
    },
};

const ARTICLE_BODY_VIEW_CHAR_LIMIT: i64 = 40_000;

#[derive(Clone, Debug)]
pub struct Database {
    path: PathBuf,
}

impl Database {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub async fn initialize(&self) -> Result<()> {
        self.with_connection(move |connection| {
            connection.pragma_update(None, "journal_mode", "WAL")?;
            connection.pragma_update(None, "synchronous", "NORMAL")?;
            migrate_schema(connection)
        })
        .await
    }

    pub async fn insert_articles(&self, articles: Vec<IncomingArticle>) -> Result<u64> {
        self.with_connection(move |connection| {
            let transaction = connection.transaction()?;
            let now = Utc::now().to_rfc3339();
            let mut inserted = 0;

            for article in articles {
                let title = article.title.trim();
                if title.is_empty() {
                    continue;
                }
                let snippet = article.snippet.unwrap_or_default();
                let changed = transaction.execute(
                    "INSERT OR IGNORE INTO articles
                        (source, title, url, first_seen_at, last_seen_at, published_at, snippet, content, has_body)
                     VALUES (?1, ?2, ?3, ?4, ?4, ?5, ?6, NULL, 0)",
                    params![
                        article.source.as_str(),
                        title,
                        article.url,
                        now,
                        article.published_at,
                        snippet
                    ],
                )?;

                if changed == 1 {
                    inserted += 1;
                } else {
                    transaction.execute(
                        "UPDATE articles
                         SET source = ?1,
                             title = ?2,
                             last_seen_at = ?3,
                             published_at = COALESCE(?4, published_at),
                             snippet = CASE WHEN ?5 = '' THEN snippet ELSE ?5 END
                         WHERE url = ?6",
                        params![
                            article.source.as_str(),
                            title,
                            now,
                            article.published_at,
                            snippet,
                            article.url
                        ],
                    )?;
                }
            }

            transaction.commit()?;
            Ok(inserted)
        })
        .await
    }

    pub async fn list_articles(
        &self,
        limit: u32,
        source: Option<NewsSource>,
    ) -> Result<Vec<Article>> {
        self.with_connection(move |connection| {
            let source = source.map(|source| source.as_str().to_owned());
            let mut statement = connection.prepare(
                "SELECT id, source, title, url, first_seen_at, last_seen_at, published_at,
                        snippet, has_body, ai_summary, ai_sentiment, ai_topics,
                        alert_urgency, alert_reason, alert_checked_at, substr(content, 1, 1200)
                 FROM articles
                 WHERE (?1 IS NULL OR source = ?1)
                 ORDER BY first_seen_at DESC, id DESC
                 LIMIT ?2",
            )?;
            let rows = statement.query_map(params![source, limit], article_from_row)?;
            rows.collect::<std::result::Result<Vec<_>, _>>()
                .map_err(MonitorError::Database)
        })
        .await
    }

    pub async fn list_articles_page(
        &self,
        limit: u32,
        source: Option<NewsSource>,
        search: String,
        sort: ArticleSort,
        page: u32,
    ) -> Result<ArticlePage> {
        let limit = limit.clamp(1, 100);
        let offset = i64::from(page.saturating_sub(1)).saturating_mul(i64::from(limit));
        self.with_connection(move |connection| {
            let source = source.map(|source| source.as_str().to_owned());
            let search = search.trim().to_owned();
            let total = connection.query_row(
                "SELECT COUNT(*)
                 FROM articles
                 WHERE (?1 IS NULL OR source = ?1)
                   AND (?2 = ''
                        OR instr(lower(title), lower(?2)) > 0
                        OR instr(lower(COALESCE(snippet, '')), lower(?2)) > 0)",
                params![source, search],
                |row| row.get::<_, i64>(0),
            )? as u64;
            let order = match sort {
                ArticleSort::Newest => "first_seen_at DESC, id DESC",
                ArticleSort::Oldest => "first_seen_at ASC, id ASC",
                ArticleSort::Urgency => {
                    "CAST(COALESCE(alert_urgency, '0') AS INTEGER) DESC, first_seen_at DESC, id DESC"
                }
            };
            let sql = format!(
                "SELECT id, source, title, url, first_seen_at, last_seen_at, published_at,
                        snippet, has_body, ai_summary, ai_sentiment, ai_topics,
                        alert_urgency, alert_reason, alert_checked_at, substr(content, 1, 1200)
                 FROM articles
                 WHERE (?1 IS NULL OR source = ?1)
                   AND (?2 = ''
                        OR instr(lower(title), lower(?2)) > 0
                        OR instr(lower(COALESCE(snippet, '')), lower(?2)) > 0)
                 ORDER BY {order}
                 LIMIT ?3 OFFSET ?4"
            );
            let mut statement = connection.prepare(&sql)?;
            let rows = statement.query_map(params![source, search, limit, offset], article_from_row)?;
            let items = rows.collect::<std::result::Result<Vec<_>, _>>()?;
            Ok(ArticlePage { items, total })
        })
        .await
    }

    pub async fn article_body(&self, article_id: i64) -> Result<Option<ArticleBodyRecord>> {
        self.with_connection(move |connection| {
            connection
                .query_row(
                    "SELECT id, source, title, url, substr(content, 1, ?1)
                     FROM articles
                     WHERE id = ?2 AND has_body <> 0 AND content IS NOT NULL
                           AND length(trim(content)) > 0",
                    params![ARTICLE_BODY_VIEW_CHAR_LIMIT, article_id],
                    |row| {
                        Ok(ArticleBodyRecord {
                            id: row.get(0)?,
                            source: row.get(1)?,
                            title: row.get(2)?,
                            url: row.get(3)?,
                            body: row.get(4)?,
                        })
                    },
                )
                .optional()
                .map_err(MonitorError::Database)
        })
        .await
    }

    pub async fn list_alerts(&self, limit: u32) -> Result<Vec<Article>> {
        self.with_connection(move |connection| {
            let mut statement = connection.prepare(
                "SELECT id, source, title, url, first_seen_at, last_seen_at, published_at,
                        snippet, has_body, ai_summary, ai_sentiment, ai_topics,
                        alert_urgency, alert_reason, alert_checked_at, substr(content, 1, 1200)
                 FROM articles
                 WHERE alert_checked_at IS NOT NULL
                   AND CAST(alert_urgency AS INTEGER) >= 7
                 ORDER BY alert_checked_at DESC, id DESC
                 LIMIT ?1",
            )?;
            let rows = statement.query_map(params![limit], article_from_row)?;
            rows.collect::<std::result::Result<Vec<_>, _>>()
                .map_err(MonitorError::Database)
        })
        .await
    }

    pub async fn export_analyzed_csv(
        &self,
        limit: u32,
        source: Option<NewsSource>,
        offset: u64,
    ) -> Result<CsvExport> {
        let limit = limit.clamp(1, 100);
        let offset = offset.min(i64::MAX as u64) as i64;
        self.with_connection(move |connection| {
            let source = source.map(|source| source.as_str().to_owned());
            let mut statement = connection.prepare(
                "SELECT id, source, title, url, ai_summary, ai_sentiment, ai_topics, ai_analyzed_at
                 FROM articles
                 WHERE ai_analyzed_at IS NOT NULL
                   AND (?1 IS NULL OR source = ?1)
                 ORDER BY ai_analyzed_at DESC, id DESC
                 LIMIT ?2 OFFSET ?3",
            )?;
            let rows =
                statement.query_map(params![source, i64::from(limit) + 1, offset], |row| {
                    Ok(vec![
                        row.get::<_, i64>(0)?.to_string(),
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Option<String>>(4)?.unwrap_or_default(),
                        row.get::<_, Option<String>>(5)?.unwrap_or_default(),
                        row.get::<_, Option<String>>(6)?.unwrap_or_default(),
                        row.get::<_, Option<String>>(7)?.unwrap_or_default(),
                    ])
                })?;
            let rows = rows.collect::<std::result::Result<Vec<_>, _>>()?;
            let has_more = rows.len() > limit as usize;

            let mut csv = String::from(
                "id,source,title,url,ai_summary,ai_sentiment,ai_topics,ai_analyzed_at\r\n",
            );
            let mut row_count = 0;
            for values in rows.iter().take(limit as usize) {
                for (index, value) in values.iter().enumerate() {
                    if index > 0 {
                        csv.push(',');
                    }
                    csv.push_str(&csv_field(value));
                }
                csv.push_str("\r\n");
                row_count += 1;
            }
            Ok(CsvExport {
                offset: offset as u64,
                row_count,
                next_offset: has_more.then_some(offset as u64 + row_count),
                csv,
            })
        })
        .await
    }

    pub async fn stats(&self) -> Result<DbStats> {
        let utc_day = Utc::now().format("%Y-%m-%d").to_string();
        self.with_connection(move |connection| {
            let (total_articles, articles_with_body, pending_analysis, analyzed_articles, high_alerts) =
                connection.query_row(
                    "SELECT COUNT(*),
                            COALESCE(SUM(CASE WHEN has_body <> 0 THEN 1 ELSE 0 END), 0),
                            COALESCE(SUM(CASE WHEN ai_analyzed_at IS NULL THEN 1 ELSE 0 END), 0),
                            COALESCE(SUM(CASE WHEN ai_analyzed_at IS NOT NULL THEN 1 ELSE 0 END), 0),
                            COALESCE(SUM(CASE WHEN alert_checked_at IS NOT NULL
                                                  AND CAST(alert_urgency AS INTEGER) >= 7
                                             THEN 1 ELSE 0 END), 0)
                     FROM articles",
                    [],
                    |row| {
                        Ok((
                            row.get::<_, i64>(0)? as u64,
                            row.get::<_, i64>(1)? as u64,
                            row.get::<_, i64>(2)? as u64,
                            row.get::<_, i64>(3)? as u64,
                            row.get::<_, i64>(4)? as u64,
                        ))
                    },
                )?;

            let mut statement = connection.prepare(
                "SELECT source, COUNT(*), MAX(last_seen_at)
                 FROM articles
                 GROUP BY source
                 ORDER BY source",
            )?;
            let rows = statement.query_map([], |row| {
                Ok(SourceStats {
                    source: row.get(0)?,
                    count: row.get::<_, i64>(1)? as u64,
                    last_seen_at: row.get(2)?,
                })
            })?;
            let by_source = rows.collect::<std::result::Result<Vec<_>, _>>()?;
            let pending_alerts = connection.query_row(
                "SELECT COUNT(*) FROM articles WHERE alert_checked_at IS NULL",
                [],
                |row| row.get::<_, i64>(0),
            )? as u64;
            let ai_calls_today = connection.query_row(
                "SELECT COUNT(*) FROM ai_calls WHERE utc_day = ?1",
                params![utc_day],
                |row| row.get::<_, i64>(0),
            )? as u64;
            let agent_runs_today = connection.query_row(
                "SELECT COUNT(*) FROM agent_runs WHERE substr(started_at, 1, 10) = ?1",
                params![utc_day],
                |row| row.get::<_, i64>(0),
            )? as u64;

            Ok(DbStats {
                total_articles,
                articles_with_body,
                pending_analysis,
                analyzed_articles,
                high_alerts,
                pending_alerts,
                ai_calls_today,
                agent_runs_today,
                by_source,
            })
        })
        .await
    }

    pub async fn append_activity(&self, level: String, message: String) -> Result<()> {
        self.with_connection(move |connection| {
            connection.execute(
                "INSERT INTO activity_events (at, level, message)
                 VALUES (?1, ?2, ?3)",
                params![Utc::now().to_rfc3339(), level, message],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn recent_activity(&self, limit: u32) -> Result<Vec<crate::models::ActivityEvent>> {
        self.with_connection(move |connection| {
            let mut statement = connection.prepare(
                "SELECT at, level, message FROM activity_events ORDER BY id DESC LIMIT ?1",
            )?;
            let rows = statement.query_map(params![limit], |row| {
                Ok(crate::models::ActivityEvent {
                    at: row.get(0)?,
                    level: row.get(1)?,
                    message: row.get(2)?,
                })
            })?;
            rows.collect::<std::result::Result<Vec<_>, _>>()
                .map_err(MonitorError::Database)
        })
        .await
    }

    pub async fn reserve_ai_call(&self, operation: String, daily_limit: u32) -> Result<String> {
        let call_id = Uuid::new_v4().to_string();
        let result_id = call_id.clone();
        let utc_day = Utc::now().format("%Y-%m-%d").to_string();
        let started_at = Utc::now().to_rfc3339();
        self.with_connection(move |connection| {
            let transaction =
                connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let used = transaction.query_row(
                "SELECT COUNT(*) FROM ai_calls WHERE utc_day = ?1",
                params![utc_day],
                |row| row.get::<_, i64>(0),
            )? as u32;
            if used >= daily_limit {
                return Err(MonitorError::AiBudgetExceeded(daily_limit));
            }
            transaction.execute(
                "INSERT INTO ai_calls
                    (call_id, utc_day, operation, started_at, status)
                 VALUES (?1, ?2, ?3, ?4, 'started')",
                params![call_id, utc_day, operation, started_at],
            )?;
            transaction.commit()?;
            Ok(result_id)
        })
        .await
    }

    pub async fn finish_ai_call(
        &self,
        call_id: String,
        status: String,
        error: Option<String>,
    ) -> Result<()> {
        self.with_connection(move |connection| {
            connection.execute(
                "UPDATE ai_calls
                 SET completed_at = ?1, status = ?2, error_message = ?3
                 WHERE call_id = ?4 AND status = 'started'",
                params![Utc::now().to_rfc3339(), status, error, call_id],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn acquire_work_lease(
        &self,
        work_type: String,
        owner_id: String,
        lease_seconds: u64,
    ) -> Result<bool> {
        let now = Utc::now();
        let now_text = now.to_rfc3339();
        let lease_seconds = lease_seconds.min(i64::MAX as u64) as i64;
        let expires_at = (now + ChronoDuration::seconds(lease_seconds)).to_rfc3339();
        self.with_connection(move |connection| {
            let transaction =
                connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            transaction.execute(
                "DELETE FROM work_leases WHERE expires_at <= ?1",
                params![now_text],
            )?;
            let changed = transaction.execute(
                "INSERT OR IGNORE INTO work_leases (work_type, owner_id, expires_at)
                 VALUES (?1, ?2, ?3)",
                params![work_type, owner_id, expires_at],
            )?;
            transaction.commit()?;
            Ok(changed == 1)
        })
        .await
    }

    pub async fn release_work_lease(&self, work_type: String, owner_id: String) -> Result<()> {
        self.with_connection(move |connection| {
            connection.execute(
                "DELETE FROM work_leases WHERE work_type = ?1 AND owner_id = ?2",
                params![work_type, owner_id],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn claim_worker_heartbeat(
        &self,
        worker_kind: String,
        instance_id: String,
        process_id: u32,
        interval_seconds: u64,
        controller: String,
        lease_seconds: u64,
    ) -> Result<bool> {
        let last_heartbeat_epoch = Utc::now().timestamp();
        let lease_seconds = lease_seconds.min(i64::MAX as u64) as i64;
        let expires_at_epoch = last_heartbeat_epoch.saturating_add(lease_seconds);
        let interval_seconds = interval_seconds.min(i64::MAX as u64) as i64;
        self.with_connection(move |connection| {
            let transaction =
                connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            transaction.execute(
                "DELETE FROM worker_heartbeats WHERE expires_at_epoch <= ?1",
                params![last_heartbeat_epoch],
            )?;
            let changed = transaction.execute(
                "INSERT INTO worker_heartbeats
                    (worker_kind, instance_id, process_id, interval_seconds, controller,
                     last_heartbeat_epoch, expires_at_epoch)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(worker_kind) DO NOTHING",
                params![
                    worker_kind,
                    instance_id,
                    process_id,
                    interval_seconds,
                    controller,
                    last_heartbeat_epoch,
                    expires_at_epoch
                ],
            )?;
            transaction.commit()?;
            Ok(changed == 1)
        })
        .await
    }

    pub async fn refresh_worker_heartbeat(
        &self,
        worker_kind: String,
        instance_id: String,
        process_id: u32,
        interval_seconds: u64,
        controller: String,
        lease_seconds: u64,
    ) -> Result<bool> {
        let last_heartbeat_epoch = Utc::now().timestamp();
        let lease_seconds = lease_seconds.min(i64::MAX as u64) as i64;
        let expires_at_epoch = last_heartbeat_epoch.saturating_add(lease_seconds);
        let interval_seconds = interval_seconds.min(i64::MAX as u64) as i64;
        self.with_connection(move |connection| {
            let changed = connection.execute(
                "UPDATE worker_heartbeats
                 SET process_id = ?1, interval_seconds = ?2, controller = ?3,
                     last_heartbeat_epoch = ?4, expires_at_epoch = ?5
                 WHERE worker_kind = ?6 AND instance_id = ?7",
                params![
                    process_id,
                    interval_seconds,
                    controller,
                    last_heartbeat_epoch,
                    expires_at_epoch,
                    worker_kind,
                    instance_id
                ],
            )?;
            Ok(changed == 1)
        })
        .await
    }

    pub async fn remove_worker_heartbeat(
        &self,
        worker_kind: String,
        instance_id: String,
    ) -> Result<()> {
        self.with_connection(move |connection| {
            connection.execute(
                "DELETE FROM worker_heartbeats
                 WHERE worker_kind = ?1 AND instance_id = ?2",
                params![worker_kind, instance_id],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn worker_statuses(&self) -> Result<HashMap<String, WorkerStatus>> {
        let now_epoch = Utc::now().timestamp();
        self.with_connection(move |connection| {
            let transaction =
                connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            transaction.execute(
                "DELETE FROM worker_heartbeats WHERE expires_at_epoch <= ?1",
                params![now_epoch],
            )?;
            let mut statement = transaction.prepare(
                "SELECT worker_kind, instance_id, process_id, interval_seconds, controller,
                        last_heartbeat_epoch, expires_at_epoch
                 FROM worker_heartbeats
                 WHERE expires_at_epoch > ?1
                 ORDER BY last_heartbeat_epoch DESC, instance_id",
            )?;
            let rows = statement.query_map(params![now_epoch], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    WorkerStatus {
                        running: true,
                        interval_seconds: Some(row.get::<_, i64>(3)? as u64),
                        instance_id: Some(row.get(1)?),
                        process_id: Some(row.get::<_, i64>(2)? as u32),
                        controller: Some(row.get(4)?),
                        last_heartbeat_at: epoch_timestamp(row.get(5)?),
                        expires_at: epoch_timestamp(row.get(6)?),
                    },
                ))
            })?;
            let mut statuses = HashMap::new();
            for row in rows {
                let (kind, status) = row?;
                statuses.entry(kind).or_insert(status);
            }
            drop(statement);
            transaction.commit()?;
            Ok(statuses)
        })
        .await
    }

    pub async fn start_agent_run(&self, run_id: String) -> Result<()> {
        self.with_connection(move |connection| {
            connection.execute(
                "INSERT INTO agent_runs (run_id, started_at, status)
                 VALUES (?1, ?2, 'running')",
                params![run_id, Utc::now().to_rfc3339()],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn finish_agent_run(
        &self,
        run_id: String,
        status: String,
        analyzed: u64,
        alerts_checked: u64,
        high_alerts: u64,
        error: Option<String>,
    ) -> Result<()> {
        self.with_connection(move |connection| {
            connection.execute(
                "UPDATE agent_runs
                 SET completed_at = ?1, status = ?2, analyzed = ?3,
                     alerts_checked = ?4, high_alerts = ?5, error_message = ?6
                 WHERE run_id = ?7 AND status = 'running'",
                params![
                    Utc::now().to_rfc3339(),
                    status,
                    analyzed as i64,
                    alerts_checked as i64,
                    high_alerts as i64,
                    error,
                    run_id
                ],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn recent_agent_runs(&self, limit: u32) -> Result<Vec<AgentRunRecord>> {
        self.with_connection(move |connection| {
            let mut statement = connection.prepare(
                "SELECT run_id, started_at, completed_at, status, analyzed,
                        alerts_checked, high_alerts, error_message
                 FROM agent_runs
                 ORDER BY started_at DESC, run_id DESC
                 LIMIT ?1",
            )?;
            let rows = statement.query_map(params![limit], |row| {
                Ok(AgentRunRecord {
                    run_id: row.get(0)?,
                    started_at: row.get(1)?,
                    completed_at: row.get(2)?,
                    status: row.get(3)?,
                    analyzed: row.get::<_, i64>(4)? as u64,
                    alerts_checked: row.get::<_, i64>(5)? as u64,
                    high_alerts: row.get::<_, i64>(6)? as u64,
                    error: row.get(7)?,
                })
            })?;
            rows.collect::<std::result::Result<Vec<_>, _>>()
                .map_err(MonitorError::Database)
        })
        .await
    }

    pub async fn analytics_summary(&self) -> Result<AnalyticsSummary> {
        self.with_connection(|connection| {
            let mut statement = connection.prepare(
                "SELECT source, ai_sentiment, ai_topics
                 FROM articles
                 WHERE ai_analyzed_at IS NOT NULL
                 ORDER BY source, id",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            })?;

            let mut sentiments = BTreeMap::<String, u64>::new();
            let mut by_source = BTreeMap::<String, BTreeMap<String, u64>>::new();
            let mut topics = BTreeMap::<String, u64>::new();
            let mut analyzed_articles = 0;

            for row in rows {
                let (source, sentiment, topic_string) = row?;
                let sentiment = sentiment.unwrap_or_else(|| "unknown".to_owned());
                analyzed_articles += 1;
                *sentiments.entry(sentiment.clone()).or_default() += 1;
                *by_source
                    .entry(source)
                    .or_default()
                    .entry(sentiment)
                    .or_default() += 1;

                if let Some(topic_string) = topic_string {
                    for topic in topic_string.split(',') {
                        let topic = topic.trim().to_lowercase();
                        if !topic.is_empty() {
                            *topics.entry(topic).or_default() += 1;
                        }
                    }
                }
            }

            let mut top_topics = counts_from_map(topics);
            top_topics.sort_by(|left, right| {
                right
                    .count
                    .cmp(&left.count)
                    .then_with(|| left.label.cmp(&right.label))
            });
            top_topics.truncate(20);

            let mut hourly_statement = connection.prepare(
                "SELECT substr(first_seen_at, 1, 13) AS hour, source, COUNT(*)
                 FROM articles
                 GROUP BY substr(first_seen_at, 1, 13), source
                 ORDER BY hour, source",
            )?;
            let hourly_rows = hourly_statement.query_map([], |row| {
                Ok(HourlySourceCount {
                    hour: row.get(0)?,
                    source: row.get(1)?,
                    count: row.get::<_, i64>(2)? as u64,
                })
            })?;
            let hourly_by_source = hourly_rows.collect::<std::result::Result<Vec<_>, _>>()?;

            let mut title_statement = connection
                .prepare("SELECT title FROM articles ORDER BY first_seen_at DESC, id DESC")?;
            let title_rows = title_statement.query_map([], |row| row.get::<_, String>(0))?;
            let mut title_counts = HashMap::new();
            for title in title_rows {
                count_title_keywords(&title?, &mut title_counts);
            }

            Ok(AnalyticsSummary {
                analyzed_articles,
                sentiments: counts_from_map(sentiments),
                by_source: by_source
                    .into_iter()
                    .map(|(source, values)| SourceAnalytics {
                        source,
                        sentiments: counts_from_map(values),
                    })
                    .collect(),
                top_topics,
                hourly_by_source,
                top_keywords: top_title_keywords_from_counts(title_counts),
            })
        })
        .await
    }

    pub async fn pending_for_analysis(
        &self,
        limit: u32,
        source: Option<NewsSource>,
    ) -> Result<Vec<ArticleForAnalysis>> {
        self.with_connection(move |connection| {
            let source = source.map(|source| source.as_str().to_owned());
            let mut statement = connection.prepare(
                "SELECT id, source, title, url, snippet, content
                 FROM articles
                 WHERE ai_analyzed_at IS NULL
                   AND (?1 IS NULL OR source = ?1)
                 ORDER BY first_seen_at ASC, id ASC
                 LIMIT ?2",
            )?;
            let rows =
                statement.query_map(params![source, limit], article_for_analysis_from_row)?;
            rows.collect::<std::result::Result<Vec<_>, _>>()
                .map_err(MonitorError::Database)
        })
        .await
    }

    pub async fn save_analysis(&self, results: Vec<ArticleAnalysis>) -> Result<u64> {
        self.with_connection(move |connection| {
            let transaction = connection.transaction()?;
            let analyzed_at = Utc::now().to_rfc3339();
            let mut saved = 0;

            for result in results {
                let changed = transaction.execute(
                    "UPDATE articles
                     SET ai_summary = ?1, ai_sentiment = ?2, ai_topics = ?3, ai_analyzed_at = ?4
                     WHERE id = ?5 AND ai_analyzed_at IS NULL",
                    params![
                        result.summary,
                        result.sentiment,
                        result.topics,
                        analyzed_at,
                        result.id
                    ],
                )?;
                saved += changed as u64;
            }

            transaction.commit()?;
            Ok(saved)
        })
        .await
    }

    pub async fn deep_dive_candidate(
        &self,
        article_id: Option<i64>,
    ) -> Result<Option<ArticleForAnalysis>> {
        self.with_connection(move |connection| {
            connection
                .query_row(
                    "SELECT id, source, title, url, snippet, content
                     FROM articles
                     WHERE has_body = 1
                       AND content IS NOT NULL
                       AND length(trim(content)) > 0
                       AND ai_analyzed_at IS NULL
                       AND (?1 IS NULL OR id = ?1)
                     ORDER BY first_seen_at DESC, id DESC
                     LIMIT 1",
                    params![article_id],
                    article_for_analysis_from_row,
                )
                .optional()
                .map_err(MonitorError::Database)
        })
        .await
    }

    pub async fn article_exists(&self, article_id: i64) -> Result<bool> {
        self.with_connection(move |connection| {
            connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM articles WHERE id = ?1)",
                    params![article_id],
                    |row| row.get::<_, bool>(0),
                )
                .map_err(MonitorError::Database)
        })
        .await
    }

    pub async fn save_deep_dive(
        &self,
        article: ArticleForAnalysis,
        analysis: DeepDiveAnalysis,
        model: String,
    ) -> Result<DeepDiveRecord> {
        if article.id != analysis.article_id {
            return Err(MonitorError::Validation(
                "deep-dive result article ID did not match the selected article".to_owned(),
            ));
        }

        self.with_connection(move |connection| {
            let created_at = Utc::now().to_rfc3339();
            let transaction =
                connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let mut record = DeepDiveRecord {
                result_id: 0,
                article_id: analysis.article_id,
                source: article.source,
                title: article.title,
                url: article.url,
                summary: analysis.summary,
                sentiment: analysis.sentiment,
                key_entities: analysis.key_entities,
                themes: analysis.themes,
                bias_assessment: analysis.bias_assessment,
                model,
                created_at,
            };
            let themes = record.themes.join(", ");
            let changed = transaction.execute(
                "UPDATE articles
                 SET ai_summary = ?1, ai_sentiment = ?2, ai_topics = ?3, ai_analyzed_at = ?4
                 WHERE id = ?5 AND has_body = 1 AND ai_analyzed_at IS NULL",
                params![
                    record.summary,
                    record.sentiment,
                    themes,
                    record.created_at,
                    record.article_id
                ],
            )?;
            if changed != 1 {
                return Err(MonitorError::DeepDiveArticleUnavailable(record.article_id));
            }
            transaction.execute(
                "INSERT INTO deep_dive_results
                    (article_id, source, title, url, summary, sentiment, key_entities_json,
                     themes_json, bias_assessment, model, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    record.article_id,
                    record.source,
                    record.title,
                    record.url,
                    record.summary,
                    record.sentiment,
                    serde_json::to_string(&record.key_entities)?,
                    serde_json::to_string(&record.themes)?,
                    record.bias_assessment,
                    record.model,
                    record.created_at,
                ],
            )?;
            record.result_id = transaction.last_insert_rowid();
            transaction.commit()?;
            Ok(record)
        })
        .await
    }

    pub async fn recent_deep_dives(&self, limit: u32) -> Result<Vec<DeepDiveRecord>> {
        self.with_connection(move |connection| {
            let mut statement = connection.prepare(
                "SELECT result_id, article_id, source, title, url, summary, sentiment,
                        key_entities_json, themes_json, bias_assessment, model, created_at
                 FROM deep_dive_results
                 ORDER BY created_at DESC, result_id DESC
                 LIMIT ?1",
            )?;
            let rows = statement.query_map(params![limit.clamp(1, 100)], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, String>(10)?,
                    row.get::<_, String>(11)?,
                ))
            })?;
            let rows = rows.collect::<std::result::Result<Vec<_>, _>>()?;
            rows.into_iter()
                .map(
                    |(
                        result_id,
                        article_id,
                        source,
                        title,
                        url,
                        summary,
                        sentiment,
                        entities_json,
                        themes_json,
                        bias_assessment,
                        model,
                        created_at,
                    )| {
                        Ok(DeepDiveRecord {
                            result_id,
                            article_id,
                            source,
                            title,
                            url,
                            summary,
                            sentiment,
                            key_entities: serde_json::from_str(&entities_json)?,
                            themes: serde_json::from_str(&themes_json)?,
                            bias_assessment,
                            model,
                            created_at,
                        })
                    },
                )
                .collect::<Result<Vec<_>>>()
        })
        .await
    }

    pub async fn pending_for_alerts(&self, limit: u32) -> Result<Vec<ArticleForAnalysis>> {
        self.with_connection(move |connection| {
            let mut statement = connection.prepare(
                "SELECT id, source, title, url, snippet, content
                 FROM articles
                 WHERE alert_checked_at IS NULL
                 ORDER BY id ASC
                 LIMIT ?1",
            )?;
            let rows = statement.query_map(params![limit], article_for_analysis_from_row)?;
            rows.collect::<std::result::Result<Vec<_>, _>>()
                .map_err(MonitorError::Database)
        })
        .await
    }

    pub async fn save_alerts(&self, results: Vec<AlertAnalysis>) -> Result<u64> {
        self.with_connection(move |connection| {
            let transaction = connection.transaction()?;
            let checked_at = Utc::now().to_rfc3339();
            let mut saved = 0;

            for result in results {
                let changed = transaction.execute(
                    "UPDATE articles
                     SET alert_urgency = ?1, alert_reason = ?2, alert_checked_at = ?3
                     WHERE id = ?4 AND alert_checked_at IS NULL",
                    params![
                        result.urgency.to_string(),
                        result.reason,
                        checked_at,
                        result.id
                    ],
                )?;
                saved += changed as u64;
            }

            transaction.commit()?;
            Ok(saved)
        })
        .await
    }

    pub async fn articles_for_body(
        &self,
        source: NewsSource,
        limit: u32,
    ) -> Result<Vec<ArticleForAnalysis>> {
        self.with_connection(move |connection| {
            let mut statement = connection.prepare(
                "SELECT id, source, title, url, snippet, content
                 FROM articles
                 WHERE source = ?1
                   AND has_body = 0
                   AND (content IS NULL OR length(content) < 100)
                 ORDER BY first_seen_at DESC, id DESC
                 LIMIT ?2",
            )?;
            let rows = statement.query_map(
                params![source.as_str(), limit],
                article_for_analysis_from_row,
            )?;
            rows.collect::<std::result::Result<Vec<_>, _>>()
                .map_err(MonitorError::Database)
        })
        .await
    }

    pub async fn save_body(&self, id: i64, body: String) -> Result<bool> {
        self.with_connection(move |connection| {
            let changed = connection.execute(
                "UPDATE articles
                 SET content = ?1, has_body = 1
                 WHERE id = ?2 AND (content IS NULL OR length(content) < 100)",
                params![body, id],
            )?;
            Ok(changed == 1)
        })
        .await
    }

    async fn with_connection<T, F>(&self, operation: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    {
        let path = self.path.clone();
        task::spawn_blocking(move || {
            if let Some(parent) = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
            {
                fs::create_dir_all(parent)?;
            }
            let mut connection = Connection::open(path)?;
            connection.busy_timeout(Duration::from_secs(5))?;
            operation(&mut connection)
        })
        .await
        .map_err(|error| MonitorError::Task(error.to_string()))?
    }
}

fn migrate_schema(connection: &mut Connection) -> Result<()> {
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS articles (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            source TEXT NOT NULL,
            title TEXT NOT NULL,
            url TEXT NOT NULL,
            first_seen_at TEXT,
            last_seen_at TEXT,
            published_at TEXT,
            snippet TEXT,
            content TEXT,
            has_body INTEGER NOT NULL DEFAULT 0,
            ai_summary TEXT,
            ai_sentiment TEXT,
            ai_topics TEXT,
            ai_analyzed_at TEXT,
            alert_urgency TEXT,
            alert_reason TEXT,
            alert_checked_at TEXT
        );",
    )?;

    let columns = article_columns(connection)?;
    for (name, definition) in [
        ("published_at", "TEXT"),
        ("snippet", "TEXT"),
        ("content", "TEXT"),
        ("has_body", "INTEGER DEFAULT 0"),
        ("first_seen_at", "TEXT"),
        ("last_seen_at", "TEXT"),
        ("ai_summary", "TEXT"),
        ("ai_sentiment", "TEXT"),
        ("ai_topics", "TEXT"),
        ("ai_analyzed_at", "TEXT"),
        ("alert_urgency", "TEXT"),
        ("alert_reason", "TEXT"),
        ("alert_checked_at", "TEXT"),
    ] {
        if !columns.contains(name) {
            connection.execute_batch(&format!(
                "ALTER TABLE articles ADD COLUMN {name} {definition};"
            ))?;
        }
    }

    let columns = article_columns(connection)?;
    let now = "strftime('%Y-%m-%dT%H:%M:%fZ','now')";
    if columns.contains("fetched_at") {
        connection.execute_batch(&format!(
            "UPDATE articles
             SET first_seen_at = COALESCE(NULLIF(first_seen_at, ''), fetched_at, {now}),
                 last_seen_at = COALESCE(NULLIF(last_seen_at, ''), fetched_at, {now});"
        ))?;
    } else {
        connection.execute_batch(&format!(
            "UPDATE articles
             SET first_seen_at = COALESCE(NULLIF(first_seen_at, ''), {now}),
                 last_seen_at = COALESCE(NULLIF(last_seen_at, ''), {now});"
        ))?;
    }
    connection.execute_batch(
        "UPDATE articles
         SET has_body = 1
         WHERE content IS NOT NULL AND length(content) > 100 AND has_body = 0;

         CREATE UNIQUE INDEX IF NOT EXISTS idx_articles_url ON articles(url);
         CREATE INDEX IF NOT EXISTS idx_articles_source ON articles(source);
         CREATE INDEX IF NOT EXISTS idx_articles_first_seen ON articles(first_seen_at);
         CREATE INDEX IF NOT EXISTS idx_articles_has_body ON articles(has_body);
         CREATE INDEX IF NOT EXISTS idx_articles_ai_pending ON articles(ai_analyzed_at, first_seen_at);
         CREATE INDEX IF NOT EXISTS idx_articles_alert_pending ON articles(alert_checked_at, id);

         CREATE TABLE IF NOT EXISTS ai_calls (
            call_id TEXT PRIMARY KEY,
            utc_day TEXT NOT NULL,
            operation TEXT NOT NULL,
            started_at TEXT NOT NULL,
            completed_at TEXT,
            status TEXT NOT NULL,
            error_message TEXT
         );
         CREATE INDEX IF NOT EXISTS idx_ai_calls_utc_day ON ai_calls(utc_day, started_at);

         CREATE TABLE IF NOT EXISTS agent_runs (
            run_id TEXT PRIMARY KEY,
            started_at TEXT NOT NULL,
            completed_at TEXT,
            status TEXT NOT NULL,
            analyzed INTEGER NOT NULL DEFAULT 0,
            alerts_checked INTEGER NOT NULL DEFAULT 0,
            high_alerts INTEGER NOT NULL DEFAULT 0,
            error_message TEXT
         );
         CREATE INDEX IF NOT EXISTS idx_agent_runs_started ON agent_runs(started_at);

         CREATE TABLE IF NOT EXISTS deep_dive_results (
            result_id INTEGER PRIMARY KEY AUTOINCREMENT,
            article_id INTEGER NOT NULL,
            source TEXT NOT NULL,
            title TEXT NOT NULL,
            url TEXT NOT NULL,
            summary TEXT NOT NULL,
            sentiment TEXT NOT NULL,
            key_entities_json TEXT NOT NULL,
            themes_json TEXT NOT NULL,
            bias_assessment TEXT NOT NULL,
            model TEXT NOT NULL,
            created_at TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_deep_dive_article_created
            ON deep_dive_results(article_id, created_at);

         CREATE TABLE IF NOT EXISTS work_leases (
            work_type TEXT PRIMARY KEY,
            owner_id TEXT NOT NULL,
            expires_at TEXT NOT NULL
         );

         CREATE TABLE IF NOT EXISTS worker_heartbeats (
            worker_kind TEXT NOT NULL,
            instance_id TEXT NOT NULL,
            process_id INTEGER NOT NULL,
            interval_seconds INTEGER NOT NULL,
            controller TEXT NOT NULL,
            last_heartbeat_epoch INTEGER NOT NULL,
            expires_at_epoch INTEGER NOT NULL,
            PRIMARY KEY (worker_kind, instance_id)
         );
         CREATE UNIQUE INDEX IF NOT EXISTS idx_worker_heartbeats_kind
            ON worker_heartbeats(worker_kind);
         CREATE INDEX IF NOT EXISTS idx_worker_heartbeats_expiry
            ON worker_heartbeats(worker_kind, expires_at_epoch);

         CREATE TABLE IF NOT EXISTS activity_events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            at TEXT NOT NULL,
            level TEXT NOT NULL,
            message TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_activity_events_at ON activity_events(at);",
    )?;
    Ok(())
}

fn article_columns(connection: &Connection) -> Result<HashSet<String>> {
    let mut statement = connection.prepare("PRAGMA table_info(articles)")?;
    let rows = statement.query_map([], |row| row.get::<_, String>(1))?;
    rows.collect::<std::result::Result<HashSet<_>, _>>()
        .map_err(MonitorError::Database)
}

fn article_from_row(row: &Row<'_>) -> rusqlite::Result<Article> {
    let urgency: Option<String> = row.get(12)?;
    Ok(Article {
        id: row.get(0)?,
        source: row.get(1)?,
        title: row.get(2)?,
        url: row.get(3)?,
        first_seen_at: row.get(4)?,
        last_seen_at: row.get(5)?,
        published_at: row.get(6)?,
        snippet: row.get(7)?,
        has_body: row.get::<_, i64>(8)? != 0,
        ai_summary: row.get(9)?,
        ai_sentiment: row.get(10)?,
        ai_topics: row.get(11)?,
        alert_urgency: urgency.and_then(|value| value.parse().ok()),
        alert_reason: row.get(13)?,
        alert_checked_at: row.get(14)?,
        body_excerpt: row.get(15)?,
    })
}

fn article_for_analysis_from_row(row: &Row<'_>) -> rusqlite::Result<ArticleForAnalysis> {
    Ok(ArticleForAnalysis {
        id: row.get(0)?,
        source: row.get(1)?,
        title: row.get(2)?,
        url: row.get(3)?,
        snippet: row.get(4)?,
        content: row.get(5)?,
    })
}

fn epoch_timestamp(epoch: i64) -> Option<String> {
    chrono::DateTime::<Utc>::from_timestamp(epoch, 0).map(|timestamp| timestamp.to_rfc3339())
}

fn counts_from_map(counts: BTreeMap<String, u64>) -> Vec<NamedCount> {
    counts
        .into_iter()
        .map(|(label, count)| NamedCount { label, count })
        .collect()
}

#[cfg(test)]
fn top_title_keywords(titles: Vec<String>) -> Vec<NamedCount> {
    let mut counts = HashMap::<String, u64>::new();
    for title in titles {
        count_title_keywords(&title, &mut counts);
    }
    top_title_keywords_from_counts(counts)
}

fn count_title_keywords(title: &str, counts: &mut HashMap<String, u64>) {
    const STOPWORDS: &[&str] = &[
        "about", "after", "also", "am", "and", "are", "as", "at", "back", "been", "being", "but",
        "by", "can", "could", "does", "down", "first", "for", "from", "had", "has", "have", "he",
        "her", "his", "how", "into", "just", "may", "more", "most", "new", "no", "not", "on",
        "one", "out", "over", "said", "says", "she", "than", "that", "the", "their", "them",
        "then", "there", "these", "they", "this", "those", "three", "through", "two", "up", "us",
        "was", "we", "were", "what", "when", "where", "which", "while", "who", "why", "will",
        "with", "would", "you", "your",
    ];
    let mut token = String::new();
    for byte in title.bytes().chain(std::iter::once(b' ')) {
        if byte.is_ascii_alphabetic() {
            token.push((byte as char).to_ascii_lowercase());
        } else {
            if token.len() >= 4 && !STOPWORDS.contains(&token.as_str()) {
                *counts.entry(std::mem::take(&mut token)).or_default() += 1;
            } else {
                token.clear();
            }
        }
    }
}

fn top_title_keywords_from_counts(counts: HashMap<String, u64>) -> Vec<NamedCount> {
    let mut keywords = counts
        .into_iter()
        .map(|(label, count)| NamedCount { label, count })
        .collect::<Vec<_>>();
    keywords.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then_with(|| left.label.cmp(&right.label))
    });
    keywords.truncate(30);
    keywords
}

fn csv_field(value: &str) -> String {
    let spreadsheet_safe = value
        .trim_start()
        .chars()
        .next()
        .is_some_and(|first| matches!(first, '=' | '+' | '-' | '@' | '\t'));
    let value = if spreadsheet_safe {
        format!("'{value}")
    } else {
        value.to_owned()
    };
    format!("\"{}\"", value.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn article(title: &str) -> IncomingArticle {
        IncomingArticle {
            source: NewsSource::Npr,
            title: title.to_owned(),
            url: "https://www.npr.org/example".to_owned(),
            published_at: None,
            snippet: Some("Short description".to_owned()),
        }
    }

    #[tokio::test]
    async fn duplicate_urls_preserve_first_seen_and_update_latest_title() {
        let directory = tempdir().expect("temporary directory");
        let database = Database::new(directory.path().join("news.db"));
        database.initialize().await.expect("initialize");

        assert_eq!(
            database
                .insert_articles(vec![article("First title")])
                .await
                .expect("insert"),
            1
        );
        let initial = database
            .list_articles(10, None)
            .await
            .expect("initial query")
            .remove(0);

        assert_eq!(
            database
                .insert_articles(vec![article("Updated title")])
                .await
                .expect("dedupe"),
            0
        );
        let updated = database
            .list_articles(10, None)
            .await
            .expect("updated query")
            .remove(0);

        assert_eq!(updated.title, "Updated title");
        assert_eq!(updated.first_seen_at, initial.first_seen_at);
    }

    #[tokio::test]
    async fn article_pages_filter_sort_and_limit_results() {
        let directory = tempdir().expect("temporary directory");
        let database = Database::new(directory.path().join("news.db"));
        database.initialize().await.expect("initialize");
        database
            .insert_articles(vec![
                IncomingArticle {
                    source: NewsSource::Npr,
                    title: "Policy update alpha".to_owned(),
                    url: "https://www.npr.org/policy-alpha".to_owned(),
                    published_at: None,
                    snippet: Some("Budget discussion".to_owned()),
                },
                IncomingArticle {
                    source: NewsSource::Bbc,
                    title: "Policy update beta".to_owned(),
                    url: "https://www.bbc.com/policy-beta".to_owned(),
                    published_at: None,
                    snippet: None,
                },
                IncomingArticle {
                    source: NewsSource::Cnn,
                    title: "Sports result".to_owned(),
                    url: "https://www.cnn.com/sports-result".to_owned(),
                    published_at: None,
                    snippet: None,
                },
            ])
            .await
            .expect("insert fixture articles");

        let first = database
            .list_articles_page(1, None, "policy".to_owned(), ArticleSort::Newest, 1)
            .await
            .expect("search newest page");
        let second = database
            .list_articles_page(1, None, "policy".to_owned(), ArticleSort::Newest, 2)
            .await
            .expect("search second page");
        assert_eq!(first.total, 2);
        assert_eq!(first.items[0].title, "Policy update beta");
        assert_eq!(second.items[0].title, "Policy update alpha");

        let npr_only = database
            .list_articles_page(
                10,
                Some(NewsSource::Npr),
                String::new(),
                ArticleSort::Oldest,
                1,
            )
            .await
            .expect("source filter");
        assert_eq!(npr_only.total, 1);
        assert_eq!(npr_only.items[0].source, "npr");
    }

    #[tokio::test]
    async fn alert_list_returns_up_to_fifty_recent_high_alerts() {
        let directory = tempdir().expect("temporary directory");
        let database = Database::new(directory.path().join("alerts.db"));
        database.initialize().await.expect("initialize");
        let incoming = (0..60)
            .map(|index| IncomingArticle {
                source: NewsSource::Npr,
                title: format!("High alert story {index}"),
                url: format!("https://www.npr.org/high-alert-{index}"),
                published_at: None,
                snippet: None,
            })
            .collect::<Vec<_>>();
        database
            .insert_articles(incoming)
            .await
            .expect("insert alerts");
        let articles = database
            .list_articles(100, None)
            .await
            .expect("load alert rows");
        database
            .save_alerts(
                articles
                    .iter()
                    .map(|article| AlertAnalysis {
                        id: article.id,
                        urgency: 8,
                        reason: "A high urgency test result.".to_owned(),
                    })
                    .collect(),
            )
            .await
            .expect("save alert results");

        assert_eq!(database.list_alerts(50).await.expect("alerts").len(), 50);
        assert_eq!(database.stats().await.expect("stats").high_alerts, 60);
    }

    #[tokio::test]
    async fn deep_dive_candidate_requires_captured_body_and_pending_analysis() {
        let directory = tempdir().expect("temporary directory");
        let database = Database::new(directory.path().join("news.db"));
        database.initialize().await.expect("initialize");
        database
            .insert_articles(vec![IncomingArticle {
                source: NewsSource::Npr,
                title: "Pending deep-dive story".to_owned(),
                url: "https://www.npr.org/deep-dive-pending".to_owned(),
                published_at: None,
                snippet: Some("Short snippet".to_owned()),
            }])
            .await
            .expect("insert fixture");
        let article = database
            .list_articles(1, None)
            .await
            .expect("list article")
            .remove(0);
        assert!(
            database
                .deep_dive_candidate(Some(article.id))
                .await
                .expect("article without a body is not eligible")
                .is_none()
        );
        database
            .save_body(article.id, "Captured full article body. ".repeat(20))
            .await
            .expect("save captured body");
        assert_eq!(
            database
                .deep_dive_candidate(Some(article.id))
                .await
                .expect("captured pending article")
                .expect("eligible body")
                .id,
            article.id
        );
        database
            .save_analysis(vec![ArticleAnalysis {
                id: article.id,
                summary: "Already analyzed.".to_owned(),
                sentiment: "neutral".to_owned(),
                topics: "public affairs".to_owned(),
            }])
            .await
            .expect("mark analyzed");
        assert!(
            database
                .deep_dive_candidate(Some(article.id))
                .await
                .expect("analyzed article is not eligible")
                .is_none()
        );
    }

    #[tokio::test]
    async fn deep_dive_persists_structured_result_and_standard_analysis_fields() {
        let directory = tempdir().expect("temporary directory");
        let database = Database::new(directory.path().join("news.db"));
        database.initialize().await.expect("initialize");
        database
            .insert_articles(vec![IncomingArticle {
                source: NewsSource::Bbc,
                title: "Deep-dive result persistence".to_owned(),
                url: "https://www.bbc.com/news/deep-dive-result".to_owned(),
                published_at: None,
                snippet: None,
            }])
            .await
            .expect("insert fixture");
        let article = database
            .list_articles(1, None)
            .await
            .expect("list article")
            .remove(0);
        database
            .save_body(article.id, "A captured report body. ".repeat(20))
            .await
            .expect("save captured body");
        let candidate = database
            .deep_dive_candidate(Some(article.id))
            .await
            .expect("load pending article")
            .expect("eligible deep-dive article");
        let record = database
            .save_deep_dive(
                candidate,
                DeepDiveAnalysis {
                    article_id: article.id,
                    summary: "First sentence. Second sentence.".to_owned(),
                    sentiment: "neutral".to_owned(),
                    key_entities: vec!["City Council".to_owned()],
                    themes: vec!["public safety".to_owned(), "local policy".to_owned()],
                    bias_assessment: "The story attributes claims to named sources.".to_owned(),
                },
                "test-model".to_owned(),
            )
            .await
            .expect("save deep dive");

        assert_eq!(record.article_id, article.id);
        assert_eq!(record.key_entities, ["City Council"]);
        assert_eq!(record.themes, ["public safety", "local policy"]);
        let saved_article = database
            .list_articles(1, None)
            .await
            .expect("read article")
            .remove(0);
        assert_eq!(
            saved_article.ai_summary.as_deref(),
            Some("First sentence. Second sentence.")
        );
        assert_eq!(saved_article.ai_sentiment.as_deref(), Some("neutral"));
        assert_eq!(
            saved_article.ai_topics.as_deref(),
            Some("public safety, local policy")
        );
        assert!(
            database
                .deep_dive_candidate(Some(article.id))
                .await
                .expect("deep dive marks article analyzed")
                .is_none()
        );
        let history = database
            .recent_deep_dives(5)
            .await
            .expect("read deep-dive history");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].result_id, record.result_id);
        assert_eq!(
            history[0].bias_assessment,
            "The story attributes claims to named sources."
        );
    }

    #[tokio::test]
    async fn analytics_include_hourly_publishers_and_ascii_title_keywords() {
        let directory = tempdir().expect("temporary directory");
        let database = Database::new(directory.path().join("news.db"));
        database.initialize().await.expect("initialize");
        database
            .insert_articles(vec![
                IncomingArticle {
                    source: NewsSource::Npr,
                    title: "The climate policy update says climate".to_owned(),
                    url: "https://www.npr.org/analytics-one".to_owned(),
                    published_at: None,
                    snippet: None,
                },
                IncomingArticle {
                    source: NewsSource::Bbc,
                    title: "Climate policy report with café leaders".to_owned(),
                    url: "https://www.bbc.com/news/analytics-two".to_owned(),
                    published_at: None,
                    snippet: None,
                },
            ])
            .await
            .expect("insert fixtures");
        database
            .with_connection(|connection| {
                connection.execute(
                    "UPDATE articles SET first_seen_at = '2019-03-04T05:00:00+00:00'
                     WHERE url = 'https://www.npr.org/analytics-one'",
                    [],
                )?;
                Ok(())
            })
            .await
            .expect("set an older source timestamp");

        let analytics = database.analytics_summary().await.expect("analytics");
        assert_eq!(analytics.hourly_by_source.len(), 2);
        assert_eq!(analytics.hourly_by_source[0].hour.len(), 13);
        assert!(
            analytics
                .hourly_by_source
                .iter()
                .any(|entry| entry.hour == "2019-03-04T05")
        );
        assert_eq!(
            analytics
                .hourly_by_source
                .iter()
                .map(|entry| entry.source.as_str())
                .collect::<HashSet<_>>(),
            HashSet::from(["bbc", "npr"])
        );
        let count = |word: &str| {
            analytics
                .top_keywords
                .iter()
                .find(|entry| entry.label == word)
                .map(|entry| entry.count)
        };
        assert_eq!(count("climate"), Some(3));
        assert_eq!(count("policy"), Some(2));
        assert_eq!(count("cafe"), None);
        assert_eq!(count("with"), None);
    }

    #[tokio::test]
    async fn analytics_return_top_twenty_topics() {
        let directory = tempdir().expect("temporary directory");
        let database = Database::new(directory.path().join("news.db"));
        database.initialize().await.expect("initialize");
        let articles = (0..21)
            .map(|index| IncomingArticle {
                source: NewsSource::Npr,
                title: format!("Topic frequency story {index}"),
                url: format!("https://www.npr.org/topic-{index}"),
                published_at: None,
                snippet: None,
            })
            .collect::<Vec<_>>();
        database
            .insert_articles(articles)
            .await
            .expect("insert topic fixtures");
        let rows = database
            .list_articles(30, None)
            .await
            .expect("load topic fixtures");
        database
            .save_analysis(
                rows.iter()
                    .enumerate()
                    .map(|(index, article)| ArticleAnalysis {
                        id: article.id,
                        summary: "A two sentence summary.".to_owned(),
                        sentiment: "neutral".to_owned(),
                        topics: format!("topic {index:02}"),
                    })
                    .collect(),
            )
            .await
            .expect("save topic analysis");

        let analytics = database.analytics_summary().await.expect("analytics");
        assert_eq!(analytics.top_topics.len(), 20);
        assert_eq!(analytics.top_topics[0].label, "topic 00");
    }

    #[test]
    fn title_keyword_scanner_caps_results_at_thirty() {
        let titles = (b'a'..=b'e')
            .flat_map(|first| {
                (b'a'..=b'g').map(move |second| format!("{}{}zz", first as char, second as char))
            })
            .collect::<Vec<_>>();
        assert_eq!(top_title_keywords(titles).len(), 30);
    }

    #[tokio::test]
    async fn article_body_view_is_bounded_and_requires_captured_body() {
        let directory = tempdir().expect("temporary directory");
        let database = Database::new(directory.path().join("news.db"));
        database.initialize().await.expect("initialize");
        database
            .insert_articles(vec![article("Body detail page")])
            .await
            .expect("insert fixture");
        let article = database
            .list_articles(1, None)
            .await
            .expect("load fixture")
            .remove(0);
        assert!(
            database
                .article_body(article.id)
                .await
                .expect("body should be unavailable before capture")
                .is_none()
        );
        database
            .save_body(
                article.id,
                "x".repeat(ARTICLE_BODY_VIEW_CHAR_LIMIT as usize + 1_000),
            )
            .await
            .expect("save captured body");
        let body = database
            .article_body(article.id)
            .await
            .expect("body view")
            .expect("captured article body");
        assert_eq!(
            body.body.chars().count(),
            ARTICLE_BODY_VIEW_CHAR_LIMIT as usize
        );
        assert_eq!(body.id, article.id);
    }

    #[tokio::test]
    async fn worker_status_is_shared_and_expired_heartbeats_are_removed() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("workers.db");
        let first = Database::new(path.clone());
        let second = Database::new(path);
        first.initialize().await.expect("initialize");
        first
            .claim_worker_heartbeat(
                "agent".to_owned(),
                "external-instance-1".to_owned(),
                4321,
                30,
                "cli".to_owned(),
                1,
            )
            .await
            .expect("register worker process");

        let active = second
            .worker_statuses()
            .await
            .expect("read worker registry");
        let agent = active.get("agent").expect("external CLI worker visible");
        assert!(agent.running);
        assert_eq!(agent.controller.as_deref(), Some("cli"));
        assert_eq!(agent.instance_id.as_deref(), Some("external-instance-1"));
        assert_eq!(agent.process_id, Some(4321));
        assert_eq!(agent.interval_seconds, Some(30));
        assert!(agent.last_heartbeat_at.is_some());
        assert!(agent.expires_at.is_some());

        tokio::time::sleep(Duration::from_millis(1_200)).await;
        let expired = second
            .worker_statuses()
            .await
            .expect("read expired worker registry");
        assert!(!expired.contains_key("agent"));
    }

    #[tokio::test]
    async fn worker_heartbeat_claim_is_exclusive_across_database_connections() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("worker-claim.db");
        let first = Database::new(path.clone());
        let second = Database::new(path);
        first.initialize().await.expect("initialize");

        assert!(
            first
                .claim_worker_heartbeat(
                    "fetch".to_owned(),
                    "first-instance".to_owned(),
                    111,
                    30,
                    "cli".to_owned(),
                    45,
                )
                .await
                .expect("first worker claim")
        );
        assert!(
            !second
                .claim_worker_heartbeat(
                    "fetch".to_owned(),
                    "second-instance".to_owned(),
                    222,
                    30,
                    "server".to_owned(),
                    45,
                )
                .await
                .expect("conflicting process cannot claim worker kind")
        );

        second
            .remove_worker_heartbeat("fetch".to_owned(), "first-instance".to_owned())
            .await
            .expect("release first worker claim");
        assert!(
            second
                .claim_worker_heartbeat(
                    "fetch".to_owned(),
                    "second-instance".to_owned(),
                    222,
                    30,
                    "server".to_owned(),
                    45,
                )
                .await
                .expect("second claim after release")
        );
    }

    #[test]
    fn title_keyword_scanner_filters_source_notebook_stopwords() {
        let keywords = top_title_keywords(vec![
            "The and for one two three back first news update".to_owned(),
        ]);
        let labels = keywords
            .into_iter()
            .map(|entry| entry.label)
            .collect::<HashSet<_>>();
        for stopword in ["three", "back", "first"] {
            assert!(!labels.contains(stopword));
        }
        assert!(labels.contains("news"));
        assert!(labels.contains("update"));
    }

    #[test]
    fn title_keyword_scanner_counts_every_title() {
        let titles = (0..10_001)
            .map(|index| format!("extraordinary report {index}"))
            .collect::<Vec<_>>();
        let keywords = top_title_keywords(titles);
        assert_eq!(
            keywords
                .iter()
                .find(|entry| entry.label == "extraordinary")
                .map(|entry| entry.count),
            Some(10_001)
        );
    }

    #[tokio::test]
    async fn initialization_migrates_legacy_fetched_at_and_ai_columns() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("legacy.db");
        let connection = Connection::open(&path).expect("legacy database");
        connection
            .execute_batch(
                "CREATE TABLE articles (
                    id INTEGER PRIMARY KEY,
                    source TEXT NOT NULL,
                    title TEXT NOT NULL,
                    url TEXT NOT NULL UNIQUE,
                    fetched_at TEXT NOT NULL
                );
                INSERT INTO articles (source, title, url, fetched_at)
                VALUES ('bbc', 'Legacy headline', 'https://www.bbc.com/news/1', '2026-01-01T00:00:00Z');",
            )
            .expect("seed legacy schema");
        drop(connection);

        let database = Database::new(path);
        database.initialize().await.expect("migrate schema");
        let rows = database
            .list_articles(10, None)
            .await
            .expect("read migrated row");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].first_seen_at, "2026-01-01T00:00:00Z");
        assert_eq!(rows[0].last_seen_at, "2026-01-01T00:00:00Z");
    }

    #[tokio::test]
    async fn csv_export_quotes_fields_and_disarms_formula_cells() {
        let directory = tempdir().expect("temporary directory");
        let database = Database::new(directory.path().join("news.db"));
        database.initialize().await.expect("initialize");
        database
            .insert_articles(vec![article("=2+2, headline")])
            .await
            .expect("insert");
        let saved_article = database
            .list_articles(1, None)
            .await
            .expect("list article")
            .remove(0);
        database
            .save_analysis(vec![ArticleAnalysis {
                id: saved_article.id,
                summary: "A summary with \"quotes\".".to_owned(),
                sentiment: "neutral".to_owned(),
                topics: "public affairs".to_owned(),
            }])
            .await
            .expect("save analysis");

        let export = database
            .export_analyzed_csv(100, None, 0)
            .await
            .expect("export csv");
        assert_eq!(export.offset, 0);
        assert_eq!(export.row_count, 1);
        assert_eq!(export.next_offset, None);
        assert!(export.csv.contains("\"'=2+2, headline\""));
        assert!(export.csv.contains("\"A summary with \"\"quotes\"\".\""));
    }

    #[tokio::test]
    async fn csv_export_pages_through_all_analyzed_articles() {
        let directory = tempdir().expect("temporary directory");
        let database = Database::new(directory.path().join("news.db"));
        database.initialize().await.expect("initialize");
        let fixtures = (0..205)
            .map(|index| IncomingArticle {
                source: NewsSource::Npr,
                title: format!("CSV export record {index}"),
                url: format!("https://www.npr.org/csv-export-{index}"),
                published_at: None,
                snippet: None,
            })
            .collect::<Vec<_>>();
        database
            .insert_articles(fixtures)
            .await
            .expect("insert export records");
        let articles = database
            .list_articles(100, None)
            .await
            .expect("read first article batch");
        let mut results = articles
            .iter()
            .map(|article| ArticleAnalysis {
                id: article.id,
                summary: "First page summary.".to_owned(),
                sentiment: "neutral".to_owned(),
                topics: "public affairs".to_owned(),
            })
            .collect::<Vec<_>>();
        let remaining = database
            .with_connection(|connection| {
                let mut statement = connection.prepare(
                    "SELECT id FROM articles ORDER BY first_seen_at DESC, id DESC LIMIT -1 OFFSET 100",
                )?;
                let rows = statement.query_map([], |row| row.get::<_, i64>(0))?;
                rows.map(|row| {
                    Ok(ArticleAnalysis {
                        id: row?,
                        summary: "Later page summary.".to_owned(),
                        sentiment: "neutral".to_owned(),
                        topics: "public affairs".to_owned(),
                    })
                })
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(MonitorError::Database)
            })
            .await
            .expect("read remaining articles");
        results.extend(remaining);
        assert_eq!(results.len(), 205);
        database
            .save_analysis(results)
            .await
            .expect("analyze all fixture rows");

        let mut offset = 0;
        let mut exported = 0;
        loop {
            let page = database
                .export_analyzed_csv(100, None, offset)
                .await
                .expect("export csv page");
            assert_eq!(page.offset, offset);
            exported += page.row_count;
            match page.next_offset {
                Some(next) => offset = next,
                None => break,
            }
        }
        assert_eq!(exported, 205);
    }

    #[tokio::test]
    async fn daily_ai_budget_is_persisted_and_shared_between_connections() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("budget.db");
        let first = Database::new(path.clone());
        let second = Database::new(path);
        first.initialize().await.expect("initialize");

        let call_id = first
            .reserve_ai_call("sentiment".to_owned(), 1)
            .await
            .expect("reserve first call");
        assert!(matches!(
            second.reserve_ai_call("urgency".to_owned(), 1).await,
            Err(MonitorError::AiBudgetExceeded(1))
        ));
        second
            .finish_ai_call(
                call_id,
                "failed".to_owned(),
                Some("provider timeout".to_owned()),
            )
            .await
            .expect("persist failed call outcome");
        assert_eq!(first.stats().await.expect("stats").ai_calls_today, 1);
    }

    #[tokio::test]
    async fn work_leases_prevent_duplicate_cross_process_cycles() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("leases.db");
        let first = Database::new(path.clone());
        let second = Database::new(path);
        first.initialize().await.expect("initialize");

        assert!(
            first
                .acquire_work_lease("agent-cycle".to_owned(), "owner-1".to_owned(), 60)
                .await
                .expect("first lease")
        );
        assert!(
            !second
                .acquire_work_lease("agent-cycle".to_owned(), "owner-2".to_owned(), 60)
                .await
                .expect("conflicting lease")
        );
        first
            .release_work_lease("agent-cycle".to_owned(), "owner-1".to_owned())
            .await
            .expect("release first lease");
        assert!(
            second
                .acquire_work_lease("agent-cycle".to_owned(), "owner-2".to_owned(), 60)
                .await
                .expect("second lease after release")
        );
    }
}
