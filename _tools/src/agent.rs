use reqwest::Client;
use uuid::Uuid;

use crate::{
    ai,
    config::AiConfig,
    db::Database,
    error::{MonitorError, Result},
    models::AgentCycleSummary,
};

const AGENT_LEASE_SECONDS: u64 = 180;

pub async fn run_once(
    database: &Database,
    client: &Client,
    config: &AiConfig,
    analysis_batch: u32,
    alert_batch: u32,
) -> Result<AgentCycleSummary> {
    if !(1..=50).contains(&analysis_batch) {
        return Err(MonitorError::Validation(
            "agent analysis batch must be between 1 and 50".to_owned(),
        ));
    }
    if !(1..=10).contains(&alert_batch) {
        return Err(MonitorError::Validation(
            "agent alert batch must be between 1 and 10".to_owned(),
        ));
    }

    let run_id = Uuid::new_v4().to_string();
    if !database
        .acquire_work_lease(
            "agent-cycle".to_owned(),
            run_id.clone(),
            AGENT_LEASE_SECONDS,
        )
        .await?
    {
        return Err(MonitorError::AgentBusy);
    }
    if let Err(error) = database.start_agent_run(run_id.clone()).await {
        let _ = database
            .release_work_lease("agent-cycle".to_owned(), run_id)
            .await;
        return Err(error);
    }

    let mut summary = AgentCycleSummary {
        run_id: run_id.clone(),
        status: "running".to_owned(),
        pending_analysis: 0,
        analyzed: 0,
        pending_alerts: 0,
        alerts_checked: 0,
        high_alerts: 0,
        skipped: Vec::new(),
        error: None,
    };

    let outcome = run_cycle_body(
        database,
        client,
        config,
        analysis_batch,
        alert_batch,
        &mut summary,
    )
    .await;
    let status = match &outcome {
        Ok(()) if summary.skipped.is_empty() => "completed",
        Ok(()) => "partial",
        Err(_) => "failed",
    }
    .to_owned();
    let error = outcome.as_ref().err().map(|error| error.to_string());
    summary.status = status.clone();
    summary.error = error.clone();

    let finish_result = database
        .finish_agent_run(
            run_id.clone(),
            status,
            summary.analyzed,
            summary.alerts_checked,
            summary.high_alerts,
            error,
        )
        .await;
    let release_result = database
        .release_work_lease("agent-cycle".to_owned(), run_id)
        .await;

    finish_result?;
    release_result?;
    outcome.map(|()| summary)
}

async fn run_cycle_body(
    database: &Database,
    client: &Client,
    config: &AiConfig,
    analysis_batch: u32,
    alert_batch: u32,
    summary: &mut AgentCycleSummary,
) -> Result<()> {
    let stats = database.stats().await?;
    summary.pending_analysis = stats.pending_analysis;
    summary.pending_alerts = stats.pending_alerts;

    if summary.pending_analysis > 0 {
        match ai::analyze_pending(database, client, config, analysis_batch, None, false).await {
            Ok(run) => summary.analyzed = run.saved,
            Err(MonitorError::AnalysisBusy) => summary
                .skipped
                .push("sentiment work lease is held by another process".to_owned()),
            Err(error) => return Err(error),
        }
    }

    if summary.pending_alerts > 0 {
        match ai::check_pending_alerts(database, client, config, alert_batch).await {
            Ok(run) => {
                summary.alerts_checked = run.checked;
                summary.high_alerts = run.raised.len() as u64;
            }
            Err(MonitorError::AlertsBusy) => summary
                .skipped
                .push("urgency work lease is held by another process".to_owned()),
            Err(error) => return Err(error),
        }
    }

    Ok(())
}
