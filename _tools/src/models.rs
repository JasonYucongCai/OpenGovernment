use serde::{Deserialize, Deserializer, Serialize};

use crate::error::{MonitorError, Result};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NewsSource {
    Npr,
    Bbc,
    Cnn,
}
impl NewsSource {
    pub const ALL: [Self; 3] = [Self::Npr, Self::Bbc, Self::Cnn];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Npr => "npr",
            Self::Bbc => "bbc",
            Self::Cnn => "cnn",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Npr => "NPR",
            Self::Bbc => "BBC",
            Self::Cnn => "CNN",
        }
    }

    pub const fn feed_url(self) -> &'static str {
        match self {
            Self::Npr => "https://text.npr.org",
            Self::Bbc => "https://feeds.bbci.co.uk/news/rss.xml",
            Self::Cnn => "https://lite.cnn.com",
        }
    }

    pub fn from_id(value: &str) -> Option<Self> {
        match value {
            "npr" => Some(Self::Npr),
            "bbc" => Some(Self::Bbc),
            "cnn" => Some(Self::Cnn),
            _ => None,
        }
    }
}

impl std::fmt::Display for NewsSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub enum Operation {
    #[serde(rename = "status")]
    Status,
    #[serde(rename = "articles.list")]
    ArticlesList,
    #[serde(rename = "articles.export")]
    ArticlesExport,
    #[serde(rename = "alerts.list")]
    AlertsList,
    #[serde(rename = "analytics.summary")]
    AnalyticsSummary,
    #[serde(rename = "activity.list")]
    ActivityList,
    #[serde(rename = "sources.list")]
    SourcesList,
    #[serde(rename = "db.info")]
    DatabaseInfo,
    #[serde(rename = "fetch.start")]
    FetchStart,
    #[serde(rename = "fetch.stop")]
    FetchStop,
    #[serde(rename = "fetch.once")]
    FetchOnce,
    #[serde(rename = "alerts.start")]
    AlertsStart,
    #[serde(rename = "alerts.stop")]
    AlertsStop,
    #[serde(rename = "alerts.check")]
    AlertsCheck,
    #[serde(rename = "sentiment.analyze")]
    SentimentAnalyze,
    #[serde(rename = "sentiment.start")]
    SentimentStart,
    #[serde(rename = "sentiment.stop")]
    SentimentStop,
    #[serde(rename = "deep_dive.run")]
    DeepDiveRun,
    #[serde(rename = "agent.run_once")]
    AgentRunOnce,
    #[serde(rename = "agent.start")]
    AgentStart,
    #[serde(rename = "agent.stop")]
    AgentStop,
}

impl std::fmt::Display for Operation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Status => "status",
            Self::ArticlesList => "articles.list",
            Self::ArticlesExport => "articles.export",
            Self::AlertsList => "alerts.list",
            Self::AnalyticsSummary => "analytics.summary",
            Self::ActivityList => "activity.list",
            Self::SourcesList => "sources.list",
            Self::DatabaseInfo => "db.info",
            Self::FetchStart => "fetch.start",
            Self::FetchStop => "fetch.stop",
            Self::FetchOnce => "fetch.once",
            Self::AlertsStart => "alerts.start",
            Self::AlertsStop => "alerts.stop",
            Self::AlertsCheck => "alerts.check",
            Self::SentimentAnalyze => "sentiment.analyze",
            Self::SentimentStart => "sentiment.start",
            Self::SentimentStop => "sentiment.stop",
            Self::DeepDiveRun => "deep_dive.run",
            Self::AgentRunOnce => "agent.run_once",
            Self::AgentStart => "agent.start",
            Self::AgentStop => "agent.stop",
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub operation: Operation,
    #[serde(default)]
    pub data: CommandData,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandData {
    pub interval_seconds: Option<u64>,
    pub limit: Option<u32>,
    pub offset: Option<u64>,
    #[serde(default, deserialize_with = "deserialize_source")]
    pub source: Option<NewsSource>,
    pub use_body: Option<bool>,
    pub article_id: Option<i64>,
    pub alert_batch: Option<u32>,
}

fn deserialize_source<'de, D>(deserializer: D) -> std::result::Result<Option<NewsSource>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<String>::deserialize(deserializer)?;
    match value.as_deref() {
        None | Some("") => Ok(None),
        Some(source) => NewsSource::from_id(source)
            .ok_or_else(|| serde::de::Error::custom("source must be npr, bbc, or cnn"))
            .map(Some),
    }
}

impl Command {
    pub fn validate(&self) -> Result<()> {
        let (allows_interval, allows_limit, allows_source, allows_body, allows_article_id) =
            match self.operation {
                Operation::ArticlesList | Operation::ArticlesExport => {
                    (false, true, true, false, false)
                }
                Operation::AlertsList => (false, true, false, false, false),
                Operation::FetchStart => (true, false, false, false, false),
                Operation::AlertsStart => (true, false, false, false, false),
                Operation::SentimentAnalyze => (false, true, true, true, false),
                Operation::SentimentStart => (true, true, false, false, false),
                Operation::AlertsCheck => (false, false, false, false, false),
                Operation::DeepDiveRun => (false, false, false, false, true),
                Operation::AgentRunOnce => (false, true, false, false, false),
                Operation::AgentStart => (true, true, false, false, false),
                _ => (false, false, false, false, false),
            };

        if self.data.interval_seconds.is_some() && !allows_interval {
            return Err(MonitorError::Validation(format!(
                "interval_seconds is not accepted for {}",
                self.operation
            )));
        }
        if self.data.limit.is_some() && !allows_limit {
            return Err(MonitorError::Validation(format!(
                "limit is not accepted for {}",
                self.operation
            )));
        }
        if self.data.offset.is_some() && self.operation != Operation::ArticlesExport {
            return Err(MonitorError::Validation(format!(
                "offset is not accepted for {}",
                self.operation
            )));
        }
        if self
            .data
            .offset
            .is_some_and(|offset| offset > i64::MAX as u64)
        {
            return Err(MonitorError::Validation(
                "offset must not exceed the supported SQLite range".to_owned(),
            ));
        }
        if self.data.source.is_some() && !allows_source {
            return Err(MonitorError::Validation(format!(
                "source is not accepted for {}",
                self.operation
            )));
        }
        if self.data.use_body.is_some() && !allows_body {
            return Err(MonitorError::Validation(format!(
                "use_body is not accepted for {}",
                self.operation
            )));
        }
        if self.data.article_id.is_some() && !allows_article_id {
            return Err(MonitorError::Validation(format!(
                "article_id is not accepted for {}",
                self.operation
            )));
        }
        if self
            .data
            .article_id
            .is_some_and(|article_id| article_id <= 0)
        {
            return Err(MonitorError::Validation(
                "article_id must be a positive integer".to_owned(),
            ));
        }
        let allows_alert_batch = matches!(
            self.operation,
            Operation::AlertsStart
                | Operation::AlertsCheck
                | Operation::AgentRunOnce
                | Operation::AgentStart
        );
        if self.data.alert_batch.is_some() && !allows_alert_batch {
            return Err(MonitorError::Validation(format!(
                "alert_batch is not accepted for {}",
                self.operation
            )));
        }
        if let Some(interval) = self.data.interval_seconds {
            let minimum = if self.operation == Operation::AlertsStart {
                3
            } else {
                5
            };
            if !(minimum..=86_400).contains(&interval) {
                return Err(MonitorError::Validation(format!(
                    "interval_seconds must be between {minimum} and 86400"
                )));
            }
        }
        if let Some(limit) = self.data.limit {
            let maximum = if matches!(
                self.operation,
                Operation::SentimentAnalyze
                    | Operation::SentimentStart
                    | Operation::AgentRunOnce
                    | Operation::AgentStart
            ) {
                50
            } else {
                100
            };
            if !(1..=maximum).contains(&limit) {
                return Err(MonitorError::Validation(format!(
                    "limit must be between 1 and {maximum}"
                )));
            }
        }
        if let Some(alert_batch) = self.data.alert_batch {
            if !(1..=10).contains(&alert_batch) {
                return Err(MonitorError::Validation(
                    "alert_batch must be between 1 and 10".to_owned(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct IncomingArticle {
    pub source: NewsSource,
    pub title: String,
    pub url: String,
    pub published_at: Option<String>,
    pub snippet: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Article {
    pub id: i64,
    pub source: String,
    pub title: String,
    pub url: String,
    pub first_seen_at: String,
    pub last_seen_at: String,
    pub published_at: Option<String>,
    pub snippet: Option<String>,
    pub body_excerpt: Option<String>,
    pub has_body: bool,
    pub ai_summary: Option<String>,
    pub ai_sentiment: Option<String>,
    pub ai_topics: Option<String>,
    pub alert_urgency: Option<i64>,
    pub alert_reason: Option<String>,
    pub alert_checked_at: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArticleSort {
    Newest,
    Oldest,
    Urgency,
}

impl ArticleSort {
    pub fn from_query(value: Option<&str>) -> Result<Self> {
        match value.unwrap_or("newest") {
            "newest" => Ok(Self::Newest),
            "oldest" => Ok(Self::Oldest),
            "urgency" => Ok(Self::Urgency),
            other => Err(MonitorError::Validation(format!(
                "unsupported article sort: {other}"
            ))),
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Newest => "newest",
            Self::Oldest => "oldest",
            Self::Urgency => "urgency",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ArticlePage {
    pub items: Vec<Article>,
    pub total: u64,
}

#[derive(Clone, Debug)]
pub struct ArticleForAnalysis {
    pub id: i64,
    pub source: String,
    pub title: String,
    pub url: String,
    pub snippet: Option<String>,
    pub content: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ArticleBodyRecord {
    pub id: i64,
    pub source: String,
    pub title: String,
    pub url: String,
    pub body: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct AnalysisPreview {
    pub selected: usize,
    pub source: Option<String>,
    pub include_body: bool,
    pub items: Vec<AnalysisPreviewItem>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AnalysisPreviewItem {
    pub id: i64,
    pub source: String,
    pub title: String,
    pub url: String,
    pub context_characters: usize,
    pub context_preview: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ArticleAnalysis {
    pub id: i64,
    pub summary: String,
    pub sentiment: String,
    pub topics: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeepDiveAnalysis {
    pub article_id: i64,
    pub summary: String,
    pub sentiment: String,
    pub key_entities: Vec<String>,
    pub themes: Vec<String>,
    pub bias_assessment: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeepDiveRecord {
    pub result_id: i64,
    pub article_id: i64,
    pub source: String,
    pub title: String,
    pub url: String,
    pub summary: String,
    pub sentiment: String,
    pub key_entities: Vec<String>,
    pub themes: Vec<String>,
    pub bias_assessment: String,
    pub model: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct AlertAnalysis {
    pub id: i64,
    pub urgency: i64,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PollSourceResult {
    pub source: String,
    pub fetched: usize,
    pub inserted: usize,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PollSummary {
    pub sources: Vec<PollSourceResult>,
    pub bodies_enriched: usize,
    pub body_errors: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct NamedCount {
    pub label: String,
    pub count: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct SourceStats {
    pub source: String,
    pub count: u64,
    pub last_seen_at: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DbStats {
    pub total_articles: u64,
    pub articles_with_body: u64,
    pub pending_analysis: u64,
    pub analyzed_articles: u64,
    pub high_alerts: u64,
    pub pending_alerts: u64,
    pub ai_calls_today: u64,
    pub agent_runs_today: u64,
    pub by_source: Vec<SourceStats>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentCycleSummary {
    pub run_id: String,
    pub status: String,
    pub pending_analysis: u64,
    pub analyzed: u64,
    pub pending_alerts: u64,
    pub alerts_checked: u64,
    pub high_alerts: u64,
    pub skipped: Vec<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentRunRecord {
    pub run_id: String,
    pub started_at: String,
    pub completed_at: Option<String>,
    pub status: String,
    pub analyzed: u64,
    pub alerts_checked: u64,
    pub high_alerts: u64,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CsvExport {
    pub offset: u64,
    pub row_count: u64,
    pub next_offset: Option<u64>,
    pub csv: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SourceAnalytics {
    pub source: String,
    pub sentiments: Vec<NamedCount>,
}

#[derive(Clone, Debug, Serialize)]
pub struct HourlySourceCount {
    pub hour: String,
    pub source: String,
    pub count: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct AnalyticsSummary {
    pub analyzed_articles: u64,
    pub sentiments: Vec<NamedCount>,
    pub by_source: Vec<SourceAnalytics>,
    pub top_topics: Vec<NamedCount>,
    pub hourly_by_source: Vec<HourlySourceCount>,
    pub top_keywords: Vec<NamedCount>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct WorkerStatus {
    pub running: bool,
    pub interval_seconds: Option<u64>,
    pub instance_id: Option<String>,
    pub process_id: Option<u32>,
    pub controller: Option<String>,
    pub last_heartbeat_at: Option<String>,
    pub expires_at: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ActivityEvent {
    pub at: String,
    pub level: String,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(operation: Operation, data: CommandData) -> Command {
        Command { operation, data }
    }

    #[test]
    fn command_validation_checks_per_operation_fields_and_ranges() {
        assert!(
            command(
                Operation::FetchStart,
                CommandData {
                    interval_seconds: Some(5),
                    ..CommandData::default()
                }
            )
            .validate()
            .is_ok()
        );
        assert!(
            command(
                Operation::FetchStart,
                CommandData {
                    interval_seconds: Some(4),
                    ..CommandData::default()
                }
            )
            .validate()
            .is_err()
        );
        assert!(
            command(
                Operation::Status,
                CommandData {
                    limit: Some(5),
                    ..CommandData::default()
                }
            )
            .validate()
            .is_err()
        );
        assert!(
            command(
                Operation::SentimentStart,
                CommandData {
                    interval_seconds: Some(30),
                    limit: Some(5),
                    ..CommandData::default()
                }
            )
            .validate()
            .is_ok()
        );
        assert!(
            command(
                Operation::SentimentStart,
                CommandData {
                    interval_seconds: Some(4),
                    limit: Some(5),
                    ..CommandData::default()
                }
            )
            .validate()
            .is_err()
        );
        assert!(
            command(
                Operation::ArticlesExport,
                CommandData {
                    offset: Some(100),
                    limit: Some(100),
                    ..CommandData::default()
                }
            )
            .validate()
            .is_ok()
        );
        assert!(
            command(
                Operation::ArticlesList,
                CommandData {
                    offset: Some(100),
                    ..CommandData::default()
                }
            )
            .validate()
            .is_err()
        );
    }

    #[test]
    fn source_and_operation_wire_names_are_stable() {
        let parsed: Command = serde_json::from_value(serde_json::json!({
            "operation": "sentiment.analyze",
            "data": {"source": "bbc", "limit": 4}
        }))
        .expect("valid command");
        assert_eq!(parsed.operation, Operation::SentimentAnalyze);
        assert_eq!(parsed.data.source, Some(NewsSource::Bbc));
    }

    #[test]
    fn blank_source_means_all_sources_and_unknown_source_is_rejected() {
        let data: CommandData =
            serde_json::from_str(r#"{"limit":10,"source":"","use_body":true}"#).unwrap();
        assert_eq!(data.limit, Some(10));
        assert!(data.source.is_none());
        assert_eq!(data.use_body, Some(true));
        assert!(serde_json::from_str::<CommandData>(r#"{"source":"unknown"}"#).is_err());
    }

    #[test]
    fn deep_dive_accepts_latest_default_or_a_positive_article_id() {
        assert!(
            command(Operation::DeepDiveRun, CommandData::default())
                .validate()
                .is_ok()
        );
        assert!(
            command(
                Operation::DeepDiveRun,
                CommandData {
                    article_id: Some(12),
                    ..CommandData::default()
                }
            )
            .validate()
            .is_ok()
        );
        assert!(
            command(
                Operation::DeepDiveRun,
                CommandData {
                    article_id: Some(0),
                    ..CommandData::default()
                }
            )
            .validate()
            .is_err()
        );
        assert!(
            command(
                Operation::Status,
                CommandData {
                    article_id: Some(12),
                    ..CommandData::default()
                }
            )
            .validate()
            .is_err()
        );
    }

    #[test]
    fn implemented_operations_and_ports_match_the_ipp_declaration() {
        let declaration: serde_json::Value =
            serde_json::from_str(include_str!("../../_source/ipp.json"))
                .expect("IPP declaration is valid JSON");
        let channel = &declaration["channels"][0];
        let input = &channel["ipp_object"]["input"];
        let output = &channel["ipp_object"]["output"];
        for port in [input, output] {
            assert!(port.get("logical_type").is_some());
            assert!(port.get("description").is_some());
            assert!(port.get("core_flow").is_some());
            assert!(port.get("accommodation").is_some());
            assert!(
                port.get("template")
                    .and_then(|value| value.get("schema"))
                    .is_some()
            );
        }

        let operation_values = input["template"]["schema"]["properties"]["operation"]["enum"]
            .as_array()
            .expect("operation enum");
        let output_operation_values =
            output["template"]["schema"]["properties"]["operation"]["enum"]
                .as_array()
                .expect("output operation enum");
        let declared = operation_values
            .iter()
            .map(|value| value.as_str().expect("operation name").to_owned())
            .collect::<std::collections::HashSet<_>>();
        let output_declared = output_operation_values
            .iter()
            .map(|value| value.as_str().expect("output operation name").to_owned())
            .collect::<std::collections::HashSet<_>>();
        let implemented = [
            Operation::Status,
            Operation::ArticlesList,
            Operation::ArticlesExport,
            Operation::AlertsList,
            Operation::AnalyticsSummary,
            Operation::ActivityList,
            Operation::SourcesList,
            Operation::DatabaseInfo,
            Operation::FetchStart,
            Operation::FetchStop,
            Operation::FetchOnce,
            Operation::AlertsStart,
            Operation::AlertsStop,
            Operation::AlertsCheck,
            Operation::SentimentAnalyze,
            Operation::SentimentStart,
            Operation::SentimentStop,
            Operation::DeepDiveRun,
            Operation::AgentRunOnce,
            Operation::AgentStart,
            Operation::AgentStop,
        ]
        .into_iter()
        .map(|operation| operation.to_string())
        .collect::<std::collections::HashSet<_>>();
        assert_eq!(declared.len(), operation_values.len());
        assert_eq!(declared, implemented);
        assert_eq!(output_declared.len(), output_operation_values.len());
        assert_eq!(output_declared, implemented);

        let output_required = output["template"]["schema"]["required"]
            .as_array()
            .expect("output required fields");
        for required in ["operation", "status", "invocation_id", "data", "error"] {
            assert!(output_required.iter().any(|value| value == required));
        }
        assert_eq!(
            declaration["internal_topology"]["edges"],
            serde_json::json!([])
        );
        assert_eq!(
            channel["ipp_executor"]["provenance"]["audit_level"],
            "summary"
        );
        assert_eq!(
            channel["ipp_executor"]["provenance"]["chain_of_custody"],
            false
        );
        assert_eq!(channel["ipp_executor"]["policy"]["rate_limit_rps"], 0);
    }
}
