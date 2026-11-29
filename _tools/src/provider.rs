use async_trait::async_trait;
use iws_agent_tools::{ReplayPolicy, ToolDescriptor, ToolFault, ToolProvider};
use serde_json::{Value, json};

use crate::{
    AppState, executor,
    models::{Command, CommandData, Operation},
};

pub const STATUS_TOOL_ID: &str = "news_monitor.status";
pub const SOURCES_TOOL_ID: &str = "news_monitor.sources";
pub const POLL_ONCE_TOOL_ID: &str = "news_monitor.poll_once";
pub const ARTICLES_TOOL_ID: &str = "news_monitor.articles";
pub const ANALYTICS_TOOL_ID: &str = "news_monitor.analytics";
pub const ALERTS_TOOL_ID: &str = "news_monitor.alerts";
pub const ANALYZE_TOOL_ID: &str = "news_monitor.analyze_pending";
pub const DEEP_DIVE_TOOL_ID: &str = "news_monitor.deep_dive";
pub const CHECK_ALERTS_TOOL_ID: &str = "news_monitor.check_alerts";
pub const RUN_AGENT_TOOL_ID: &str = "news_monitor.agent_run_once";
pub const EXPORT_TOOL_ID: &str = "news_monitor.export_csv";

const MAX_REQUEST_BYTES: usize = 4096;
const MAX_RESULT_BYTES: usize = 512 * 1024;

pub struct NewsMonitorTools {
    state: AppState,
    descriptors: Vec<ToolDescriptor>,
}

impl NewsMonitorTools {
    pub fn new(state: AppState) -> Self {
        Self {
            state,
            descriptors: vec![
                descriptor(
                    STATUS_TOOL_ID,
                    "Read News Monitor database, AI budget, and independent worker status.",
                    empty_schema(),
                    json!({"type":"object"}),
                    ReplayPolicy::Idempotent,
                ),
                descriptor(
                    SOURCES_TOOL_ID,
                    "List the fixed NPR, BBC, and CNN sources configured by News Monitor.",
                    empty_schema(),
                    json!({"type":"array"}),
                    ReplayPolicy::Idempotent,
                ),
                descriptor(
                    POLL_ONCE_TOOL_ID,
                    "Fetch one bounded batch from fixed public sources and store headlines locally.",
                    empty_schema(),
                    json!({"type":"object"}),
                    ReplayPolicy::NonIdempotent,
                ),
                descriptor(
                    DEEP_DIVE_TOOL_ID,
                    "Deep-dive one pending article with captured body text and persist a structured result.",
                    json!({
                        "type":"object",
                        "properties":{"article_id":{"type":"integer","minimum":1}},
                        "required":["article_id"],
                        "additionalProperties":false
                    }),
                    json!({"type":"object"}),
                    ReplayPolicy::NonIdempotent,
                ),
                descriptor(
                    ARTICLES_TOOL_ID,
                    "Read a bounded page of articles, optionally filtered by publisher.",
                    json!({
                        "type":"object",
                        "properties":{
                            "limit":{"type":"integer","minimum":1,"maximum":100},
                            "source":{"type":"string","enum":["npr","bbc","cnn"]}
                        },
                        "additionalProperties":false
                    }),
                    json!({"type":"array"}),
                    ReplayPolicy::Idempotent,
                ),
                descriptor(
                    ANALYTICS_TOOL_ID,
                    "Read hourly source trends, title keywords, sentiment-by-source, and topic frequency.",
                    empty_schema(),
                    json!({"type":"object"}),
                    ReplayPolicy::Idempotent,
                ),
                descriptor(
                    ALERTS_TOOL_ID,
                    "Read a bounded page of persisted high-urgency alerts.",
                    json!({
                        "type":"object",
                        "properties":{"limit":{"type":"integer","minimum":1,"maximum":100}},
                        "additionalProperties":false
                    }),
                    json!({"type":"array"}),
                    ReplayPolicy::Idempotent,
                ),
                descriptor(
                    ANALYZE_TOOL_ID,
                    "Analyze a bounded batch of pending articles using the configured provider.",
                    json!({
                        "type":"object",
                        "properties":{
                            "limit":{"type":"integer","minimum":1,"maximum":50},
                            "source":{"type":"string","enum":["npr","bbc","cnn"]},
                            "use_body":{"type":"boolean"}
                        },
                        "additionalProperties":false
                    }),
                    json!({"type":"object"}),
                    ReplayPolicy::NonIdempotent,
                ),
                descriptor(
                    CHECK_ALERTS_TOOL_ID,
                    "Run one bounded urgency-only check on unprocessed headlines.",
                    alert_request_schema(),
                    json!({"type":"object"}),
                    ReplayPolicy::NonIdempotent,
                ),
                descriptor(
                    RUN_AGENT_TOOL_ID,
                    "Run one persisted agent cycle: bounded pending sentiment analysis followed by urgency triage.",
                    agent_request_schema(),
                    json!({"type":"object"}),
                    ReplayPolicy::NonIdempotent,
                ),
                descriptor(
                    EXPORT_TOOL_ID,
                    "Export a page of analyzed records as CSV; use `offset` to page through all results.",
                    json!({
                        "type":"object",
                        "properties":{
                            "limit":{"type":"integer","minimum":1,"maximum":100},
                            "offset":{"type":"integer","minimum":0},
                            "source":{"type":"string","enum":["npr","bbc","cnn"]}
                        },
                        "additionalProperties":false
                    }),
                    json!({"type":"object"}),
                    ReplayPolicy::Idempotent,
                ),
            ],
        }
    }
}

#[async_trait]
impl ToolProvider for NewsMonitorTools {
    fn descriptors(&self) -> &[ToolDescriptor] {
        &self.descriptors
    }

    async fn invoke(&self, tool_id: &str, request: Value) -> Result<Value, ToolFault> {
        let encoded = serde_json::to_vec(&request).map_err(|_| ToolFault::InvalidRequest)?;
        if encoded.len() > MAX_REQUEST_BYTES {
            return Err(ToolFault::LimitExceeded);
        }

        let (operation, data) = command_for(tool_id, request)?;
        let output = executor::execute(&self.state, Command { operation, data })
            .await
            .map_err(|failure| match failure.error {
                crate::MonitorError::Validation(_) => ToolFault::InvalidRequest,
                crate::MonitorError::ArticleNotFound(_)
                | crate::MonitorError::DeepDiveArticleUnavailable(_)
                | crate::MonitorError::NoPendingDeepDiveArticle => ToolFault::InvalidRequest,
                crate::MonitorError::AiNotConfigured
                | crate::MonitorError::AiBudgetExceeded(_)
                | crate::MonitorError::AnalysisBusy
                | crate::MonitorError::AlertsBusy
                | crate::MonitorError::DeepDiveBusy
                | crate::MonitorError::AgentBusy
                | crate::MonitorError::WorkerAlreadyRunning(_)
                | crate::MonitorError::PollBusy => ToolFault::LimitExceeded,
                _ => ToolFault::ExecutionFailed,
            })?;
        if serde_json::to_vec(&output.result)
            .map_err(|_| ToolFault::InvalidResult)?
            .len()
            > MAX_RESULT_BYTES
        {
            return Err(ToolFault::LimitExceeded);
        }
        Ok(output.result)
    }
}

fn command_for(tool_id: &str, request: Value) -> Result<(Operation, CommandData), ToolFault> {
    let operation = match tool_id {
        STATUS_TOOL_ID => Operation::Status,
        SOURCES_TOOL_ID => Operation::SourcesList,
        POLL_ONCE_TOOL_ID => Operation::FetchOnce,
        ARTICLES_TOOL_ID => Operation::ArticlesList,
        ANALYTICS_TOOL_ID => Operation::AnalyticsSummary,
        ALERTS_TOOL_ID => Operation::AlertsList,
        ANALYZE_TOOL_ID => Operation::SentimentAnalyze,
        DEEP_DIVE_TOOL_ID => Operation::DeepDiveRun,
        CHECK_ALERTS_TOOL_ID => Operation::AlertsCheck,
        RUN_AGENT_TOOL_ID => Operation::AgentRunOnce,
        EXPORT_TOOL_ID => Operation::ArticlesExport,
        _ => return Err(ToolFault::NotFound),
    };
    let data: CommandData =
        serde_json::from_value(request).map_err(|_| ToolFault::InvalidRequest)?;
    let command = Command { operation, data };
    command.validate().map_err(|_| ToolFault::InvalidRequest)?;
    Ok((operation, command.data))
}

fn empty_schema() -> Value {
    json!({"type":"object","properties":{},"additionalProperties":false})
}

fn alert_request_schema() -> Value {
    json!({
        "type":"object",
        "properties":{
            "alert_batch":{"type":"integer","minimum":1,"maximum":10}
        },
        "additionalProperties":false
    })
}

fn agent_request_schema() -> Value {
    json!({
        "type":"object",
        "properties":{
            "limit":{"type":"integer","minimum":1,"maximum":50},
            "alert_batch":{"type":"integer","minimum":1,"maximum":10}
        },
        "additionalProperties":false
    })
}

fn descriptor(
    tool_id: &str,
    description: &str,
    request_schema: Value,
    result_schema: Value,
    replay_policy: ReplayPolicy,
) -> ToolDescriptor {
    ToolDescriptor {
        tool_id: tool_id.to_owned(),
        version: "1".to_owned(),
        description: description.to_owned(),
        request_schema,
        result_schema,
        authority_scope: "news_monitor:local".to_owned(),
        replay_policy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AppConfig, Database, config::build_http_client};
    use serde_json::json;

    #[tokio::test]
    async fn exposes_bounded_news_tools_and_rejects_unexpected_inputs() {
        let directory = tempfile::tempdir().unwrap();
        let database_path = directory.path().join("news.sqlite3");
        let database = Database::new(database_path.clone());
        database.initialize().await.unwrap();
        let config = AppConfig {
            database_path,
            bind_address: "127.0.0.1:0".parse().unwrap(),
            ai: None,
        };
        let state = AppState::new(config, database, build_http_client().unwrap());
        let provider = NewsMonitorTools::new(state);

        let status = provider.invoke(STATUS_TOOL_ID, json!({})).await.unwrap();
        assert!(status["database"].is_object());
        assert!(provider.descriptors().len() >= 11);
        assert!(
            provider
                .descriptors()
                .iter()
                .any(|descriptor| descriptor.tool_id == DEEP_DIVE_TOOL_ID)
        );
        assert_eq!(
            provider
                .invoke(POLL_ONCE_TOOL_ID, json!({"url":"https://example.com"}))
                .await,
            Err(ToolFault::InvalidRequest)
        );
        assert_eq!(
            provider
                .invoke(DEEP_DIVE_TOOL_ID, json!({"article_id":0}))
                .await,
            Err(ToolFault::InvalidRequest)
        );
        assert_eq!(
            provider
                .descriptors()
                .iter()
                .find(|descriptor| descriptor.tool_id == POLL_ONCE_TOOL_ID)
                .unwrap()
                .replay_policy,
            ReplayPolicy::NonIdempotent
        );
    }
}
