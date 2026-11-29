use serde_json::{Value, json};

use crate::{
    app::AppState,
    error::Result,
    models::{Command, Operation},
};

pub async fn invoke(state: &AppState, command: &Command) -> Result<Value> {
    let data = &command.data;
    match command.operation {
        Operation::Status => Ok(serde_json::to_value(state.status().await?)?),
        Operation::ArticlesList => Ok(serde_json::to_value(
            state
                .database
                .list_articles(data.limit.unwrap_or(50), data.source)
                .await?,
        )?),
        Operation::ArticlesExport => Ok(serde_json::to_value(
            state
                .database
                .export_analyzed_csv(
                    data.limit.unwrap_or(100),
                    data.source,
                    data.offset.unwrap_or(0),
                )
                .await?,
        )?),
        Operation::AlertsList => Ok(serde_json::to_value(
            state.database.list_alerts(data.limit.unwrap_or(10)).await?,
        )?),
        Operation::AnalyticsSummary => Ok(serde_json::to_value(state.analytics().await?)?),
        Operation::ActivityList => Ok(serde_json::to_value(state.activity(50).await?)?),
        Operation::SourcesList => Ok(serde_json::to_value(state.sources())?),
        Operation::DatabaseInfo => Ok(json!({
            "database_path": state.config.database_path.to_string_lossy()
        })),
        Operation::FetchStart => Ok(serde_json::to_value(
            state
                .start_fetcher(data.interval_seconds.unwrap_or(30))
                .await?,
        )?),
        Operation::FetchStop => Ok(json!({"stopped": state.stop_fetcher().await?})),
        Operation::FetchOnce => Ok(serde_json::to_value(state.poll_once().await?)?),
        Operation::AlertsStart => Ok(serde_json::to_value(
            state
                .start_alert_checker(
                    data.interval_seconds.unwrap_or(10),
                    data.alert_batch.unwrap_or(3),
                )
                .await?,
        )?),
        Operation::AlertsStop => Ok(json!({"stopped": state.stop_alert_checker().await?})),
        Operation::AlertsCheck => Ok(serde_json::to_value(
            state
                .check_alerts_once(data.alert_batch.unwrap_or(3))
                .await?,
        )?),
        Operation::SentimentAnalyze => Ok(serde_json::to_value(
            state
                .analyze(
                    data.limit.unwrap_or(10),
                    data.source,
                    data.use_body.unwrap_or(false),
                )
                .await?,
        )?),
        Operation::SentimentStart => Ok(serde_json::to_value(
            state
                .start_sentiment_analyzer(
                    data.interval_seconds.unwrap_or(30),
                    data.limit.unwrap_or(5),
                )
                .await?,
        )?),
        Operation::SentimentStop => Ok(json!({
            "stopped": state.stop_sentiment_analyzer().await?
        })),
        Operation::DeepDiveRun => {
            let record = match data.article_id {
                Some(article_id) => state.deep_dive(article_id).await?,
                None => state.deep_dive_latest().await?,
            };
            Ok(serde_json::to_value(record)?)
        }
        Operation::AgentRunOnce => Ok(serde_json::to_value(
            state
                .agent_once(data.limit.unwrap_or(5), data.alert_batch.unwrap_or(3))
                .await?,
        )?),
        Operation::AgentStart => Ok(serde_json::to_value(
            state
                .start_agent(
                    data.interval_seconds.unwrap_or(30),
                    data.limit.unwrap_or(5),
                    data.alert_batch.unwrap_or(3),
                )
                .await?,
        )?),
        Operation::AgentStop => Ok(json!({"stopped": state.stop_agent().await?})),
    }
}
