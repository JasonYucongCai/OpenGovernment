use std::{future::Future, sync::Arc, time::Duration};

use reqwest::Client;
use serde::Serialize;
use tokio::{
    sync::{Mutex, Semaphore, watch},
    task::JoinHandle,
    time::{self, MissedTickBehavior},
};
use uuid::Uuid;

use crate::{
    agent,
    ai::{self, AlertRun, AnalysisRun},
    config::{AiConfig, AppConfig},
    db::Database,
    error::{MonitorError, Result},
    fetch::{self, SourceInfo},
    models::{
        ActivityEvent, AnalysisPreview, AnalysisPreviewItem, AnalyticsSummary, DbStats,
        DeepDiveRecord, NewsSource, PollSummary, WorkerStatus,
    },
};

const DEEP_DIVE_LEASE_SECONDS: u64 = 180;
const WORKER_HEARTBEAT_SECONDS: u64 = 10;
const WORKER_HEARTBEAT_LEASE_SECONDS: u64 = 45;

#[derive(Clone)]
pub struct AppState {
    pub(crate) config: Arc<AppConfig>,
    pub(crate) database: Database,
    pub(crate) client: Client,
    workers: Arc<Mutex<Workers>>,
    poll_gate: Arc<Mutex<()>>,
    analysis_gate: Arc<Semaphore>,
    worker_controller: &'static str,
}

#[derive(Default)]
struct Workers {
    fetch: Option<ManagedWorker>,
    alerts: Option<ManagedWorker>,
    sentiment: Option<ManagedWorker>,
    agent: Option<ManagedWorker>,
}

struct ManagedWorker {
    interval_seconds: u64,
    instance_id: String,
    cancel: watch::Sender<bool>,
    task: JoinHandle<()>,
}

#[derive(Clone, Copy)]
enum WorkerKind {
    Fetch,
    Alerts,
    Sentiment,
    Agent,
}

impl WorkerKind {
    const fn label(self) -> &'static str {
        match self {
            Self::Fetch => "news fetcher",
            Self::Alerts => "high-alert checker",
            Self::Sentiment => "continuous sentiment analyzer",
            Self::Agent => "automatic news agent",
        }
    }

    fn slot<'a>(self, workers: &'a mut Workers) -> &'a mut Option<ManagedWorker> {
        match self {
            Self::Fetch => &mut workers.fetch,
            Self::Alerts => &mut workers.alerts,
            Self::Sentiment => &mut workers.sentiment,
            Self::Agent => &mut workers.agent,
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::Fetch => "fetch",
            Self::Alerts => "alerts",
            Self::Sentiment => "sentiment",
            Self::Agent => "agent",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct MonitorStatus {
    pub database: DbStats,
    pub fetcher: WorkerStatus,
    pub high_alert_checker: WorkerStatus,
    pub sentiment_analyzer: WorkerStatus,
    pub agent: WorkerStatus,
    pub ai_configured: bool,
    pub ai_model: Option<String>,
    pub ai_max_calls_per_day: Option<u32>,
    pub urgency_threshold: i64,
}

impl AppState {
    pub fn new(config: AppConfig, database: Database, client: Client) -> Self {
        Self::with_worker_controller(config, database, client, "server")
    }

    pub fn new_cli(config: AppConfig, database: Database, client: Client) -> Self {
        Self::with_worker_controller(config, database, client, "cli")
    }

    fn with_worker_controller(
        config: AppConfig,
        database: Database,
        client: Client,
        worker_controller: &'static str,
    ) -> Self {
        Self {
            config: Arc::new(config),
            database,
            client,
            workers: Arc::new(Mutex::new(Workers::default())),
            poll_gate: Arc::new(Mutex::new(())),
            analysis_gate: Arc::new(Semaphore::new(1)),
            worker_controller,
        }
    }

    pub async fn status(&self) -> Result<MonitorStatus> {
        let database = self.database.stats().await?;
        let workers = self.database.worker_statuses().await?;
        Ok(MonitorStatus {
            database,
            fetcher: workers
                .get(WorkerKind::Fetch.key())
                .cloned()
                .unwrap_or_default(),
            high_alert_checker: workers
                .get(WorkerKind::Alerts.key())
                .cloned()
                .unwrap_or_default(),
            sentiment_analyzer: workers
                .get(WorkerKind::Sentiment.key())
                .cloned()
                .unwrap_or_default(),
            agent: workers
                .get(WorkerKind::Agent.key())
                .cloned()
                .unwrap_or_default(),
            ai_configured: self.config.ai.is_some(),
            ai_model: self
                .config
                .ai
                .as_ref()
                .map(|settings| settings.model.clone()),
            ai_max_calls_per_day: self
                .config
                .ai
                .as_ref()
                .map(|settings| settings.max_calls_per_day),
            urgency_threshold: ai::DEFAULT_ALERT_THRESHOLD,
        })
    }

    pub async fn analytics(&self) -> Result<AnalyticsSummary> {
        self.database.analytics_summary().await
    }

    pub async fn activity(&self, limit: u32) -> Result<Vec<ActivityEvent>> {
        self.database.recent_activity(limit).await
    }

    pub fn sources(&self) -> Vec<SourceInfo> {
        fetch::source_catalog()
    }

    pub async fn poll_once(&self) -> Result<PollSummary> {
        let _poll_permit = self
            .poll_gate
            .clone()
            .try_lock_owned()
            .map_err(|_| MonitorError::PollBusy)?;
        let summary = fetch::poll_once(&self.database, &self.client).await?;
        for source in &summary.sources {
            match &source.error {
                Some(error) => {
                    self.record_activity(
                        "ERROR",
                        format!("{} fetch failed: {error}", source.source.to_uppercase()),
                    )
                    .await;
                }
                None => {
                    self.record_activity(
                        "INFO",
                        format!(
                            "{} fetched {}, {} new",
                            source.source.to_uppercase(),
                            source.fetched,
                            source.inserted
                        ),
                    )
                    .await;
                }
            }
        }
        if summary.bodies_enriched > 0 {
            self.record_activity(
                "INFO",
                format!("Enriched {} article bodies", summary.bodies_enriched),
            )
            .await;
        }
        for error in &summary.body_errors {
            self.record_activity("WARN", error.clone()).await;
        }
        Ok(summary)
    }

    pub async fn analyze(
        &self,
        limit: u32,
        source: Option<NewsSource>,
        use_body: bool,
    ) -> Result<AnalysisRun> {
        let _permit = self
            .analysis_gate
            .clone()
            .try_acquire_owned()
            .map_err(|_| MonitorError::AnalysisBusy)?;
        let config = self.ai_config()?;
        let run = ai::analyze_pending(
            &self.database,
            &self.client,
            config,
            limit,
            source,
            use_body,
        )
        .await?;
        if run.selected > 0 {
            self.record_activity(
                "INFO",
                format!(
                    "Sentiment analysis saved {} of {} selected items",
                    run.saved, run.selected
                ),
            )
            .await;
        }
        Ok(run)
    }

    pub async fn preview_analysis(
        &self,
        limit: u32,
        source: Option<NewsSource>,
        use_body: bool,
    ) -> Result<AnalysisPreview> {
        if !(1..=50).contains(&limit) {
            return Err(MonitorError::Validation(
                "analysis preview batch size must be between 1 and 50".to_owned(),
            ));
        }
        let articles = self.database.pending_for_analysis(limit, source).await?;
        let items = articles
            .into_iter()
            .map(|article| {
                let context = if use_body {
                    article
                        .content
                        .as_deref()
                        .filter(|value| !value.trim().is_empty())
                } else {
                    article.snippet.as_deref()
                }
                .unwrap_or_default();
                AnalysisPreviewItem {
                    id: article.id,
                    source: article.source,
                    title: article.title,
                    url: article.url,
                    context_characters: context.chars().count(),
                    context_preview: context.chars().take(240).collect(),
                }
            })
            .collect::<Vec<_>>();
        Ok(AnalysisPreview {
            selected: items.len(),
            source: source.map(|source| source.as_str().to_owned()),
            include_body: use_body,
            items,
        })
    }

    pub async fn deep_dive(&self, article_id: i64) -> Result<DeepDiveRecord> {
        self.deep_dive_target(Some(article_id)).await
    }

    pub async fn deep_dive_latest(&self) -> Result<DeepDiveRecord> {
        self.deep_dive_target(None).await
    }

    async fn deep_dive_target(&self, article_id: Option<i64>) -> Result<DeepDiveRecord> {
        let config = self.ai_config()?;
        let owner_id = Uuid::new_v4().to_string();
        if !self
            .database
            .acquire_work_lease(
                "sentiment".to_owned(),
                owner_id.clone(),
                DEEP_DIVE_LEASE_SECONDS,
            )
            .await?
        {
            return Err(MonitorError::DeepDiveBusy);
        }

        let outcome = async {
            let article = match self.database.deep_dive_candidate(article_id).await? {
                Some(article) => article,
                None => match article_id {
                    Some(id) => {
                        if self.database.article_exists(id).await? {
                            return Err(MonitorError::DeepDiveArticleUnavailable(id));
                        }
                        return Err(MonitorError::ArticleNotFound(id));
                    }
                    None => return Err(MonitorError::NoPendingDeepDiveArticle),
                },
            };
            let analysis =
                ai::deep_dive_article(&self.database, &self.client, config, &article).await?;
            self.database
                .save_deep_dive(article, analysis, config.model.clone())
                .await
        }
        .await;
        let release = self
            .database
            .release_work_lease("sentiment".to_owned(), owner_id)
            .await;
        let result = match (outcome, release) {
            (Err(error), _) => Err(error),
            (Ok(_), Err(error)) => Err(error),
            (Ok(record), Ok(())) => Ok(record),
        };
        if let Ok(record) = &result {
            self.record_activity(
                "INFO",
                format!(
                    "Deep dive saved for article {} (result {})",
                    record.article_id, record.result_id
                ),
            )
            .await;
        }
        result
    }

    pub async fn start_fetcher(&self, interval_seconds: u64) -> Result<WorkerStatus> {
        self.start_worker(
            WorkerKind::Fetch,
            interval_seconds,
            move |state, receiver| async move {
                state.fetch_loop(interval_seconds, receiver).await;
            },
        )
        .await
    }

    pub async fn stop_fetcher(&self) -> Result<bool> {
        self.stop_worker(WorkerKind::Fetch).await
    }

    pub async fn start_alert_checker(
        &self,
        interval_seconds: u64,
        batch_size: u32,
    ) -> Result<WorkerStatus> {
        self.ai_config()?;
        if !(3..=86_400).contains(&interval_seconds) {
            return Err(MonitorError::Validation(
                "alert interval must be between 3 and 86400 seconds".to_owned(),
            ));
        }
        if !(1..=10).contains(&batch_size) {
            return Err(MonitorError::Validation(
                "alert batch must be between 1 and 10".to_owned(),
            ));
        }
        self.start_worker(
            WorkerKind::Alerts,
            interval_seconds,
            move |state, receiver| async move {
                state
                    .alert_loop(interval_seconds, batch_size, receiver)
                    .await;
            },
        )
        .await
    }

    pub async fn stop_alert_checker(&self) -> Result<bool> {
        self.stop_worker(WorkerKind::Alerts).await
    }

    pub async fn start_sentiment_analyzer(
        &self,
        interval_seconds: u64,
        batch_size: u32,
    ) -> Result<WorkerStatus> {
        self.ai_config()?;
        if !(5..=86_400).contains(&interval_seconds) {
            return Err(MonitorError::Validation(
                "sentiment interval must be between 5 and 86400 seconds".to_owned(),
            ));
        }
        if !(1..=50).contains(&batch_size) {
            return Err(MonitorError::Validation(
                "sentiment batch size must be between 1 and 50".to_owned(),
            ));
        }
        self.start_worker(
            WorkerKind::Sentiment,
            interval_seconds,
            move |state, receiver| async move {
                state
                    .sentiment_loop(interval_seconds, batch_size, receiver)
                    .await;
            },
        )
        .await
    }

    pub async fn stop_sentiment_analyzer(&self) -> Result<bool> {
        self.stop_worker(WorkerKind::Sentiment).await
    }

    pub async fn agent_once(
        &self,
        analysis_batch: u32,
        alert_batch: u32,
    ) -> Result<crate::models::AgentCycleSummary> {
        let config = self.ai_config()?;
        let summary = agent::run_once(
            &self.database,
            &self.client,
            config,
            analysis_batch,
            alert_batch,
        )
        .await?;
        self.record_activity(
            if summary.status == "completed" {
                "INFO"
            } else {
                "WARN"
            },
            format!(
                "Agent cycle {}: analyzed {}, urgency-checked {}, high alerts {}",
                summary.status, summary.analyzed, summary.alerts_checked, summary.high_alerts
            ),
        )
        .await;
        Ok(summary)
    }

    pub async fn start_agent(
        &self,
        interval_seconds: u64,
        analysis_batch: u32,
        alert_batch: u32,
    ) -> Result<WorkerStatus> {
        self.ai_config()?;
        if !(5..=86_400).contains(&interval_seconds) {
            return Err(MonitorError::Validation(
                "agent interval must be between 5 and 86400 seconds".to_owned(),
            ));
        }
        if !(1..=50).contains(&analysis_batch) || !(1..=10).contains(&alert_batch) {
            return Err(MonitorError::Validation(
                "agent batches are outside their bounds".to_owned(),
            ));
        }
        self.start_worker(
            WorkerKind::Agent,
            interval_seconds,
            move |state, receiver| async move {
                state
                    .agent_loop(interval_seconds, analysis_batch, alert_batch, receiver)
                    .await;
            },
        )
        .await
    }

    pub async fn stop_agent(&self) -> Result<bool> {
        self.stop_worker(WorkerKind::Agent).await
    }

    pub async fn stop_all_workers(&self) -> Result<()> {
        self.stop_worker(WorkerKind::Fetch).await?;
        self.stop_worker(WorkerKind::Alerts).await?;
        self.stop_worker(WorkerKind::Sentiment).await?;
        self.stop_worker(WorkerKind::Agent).await?;
        Ok(())
    }

    pub async fn run_fetch_loop(&self, interval_seconds: u64) -> Result<()> {
        self.start_fetcher(interval_seconds).await?;
        self.wait_worker_or_ctrl_c(WorkerKind::Fetch).await
    }

    pub async fn run_alert_loop(&self, interval_seconds: u64, batch_size: u32) -> Result<()> {
        self.start_alert_checker(interval_seconds, batch_size)
            .await?;
        self.wait_worker_or_ctrl_c(WorkerKind::Alerts).await
    }

    pub async fn run_agent_loop(
        &self,
        interval_seconds: u64,
        analysis_batch: u32,
        alert_batch: u32,
    ) -> Result<()> {
        self.start_agent(interval_seconds, analysis_batch, alert_batch)
            .await?;
        self.wait_worker_or_ctrl_c(WorkerKind::Agent).await
    }

    pub async fn run_sentiment_loop(&self, interval_seconds: u64, batch_size: u32) -> Result<()> {
        self.start_sentiment_analyzer(interval_seconds, batch_size)
            .await?;
        self.wait_worker_or_ctrl_c(WorkerKind::Sentiment).await
    }

    async fn wait_worker_or_ctrl_c(&self, kind: WorkerKind) -> Result<()> {
        let mut worker_error = None;
        let completed = {
            let mut workers = self.workers.lock().await;
            let worker = kind
                .slot(&mut workers)
                .as_mut()
                .ok_or_else(|| MonitorError::Task(format!("{} was not started", kind.label())))?;
            tokio::select! {
                result = &mut worker.task => {
                    worker_error = result.err().map(|error| error.to_string());
                    true
                }
                signal = tokio::signal::ctrl_c() => {
                    signal.map_err(|error| {
                        MonitorError::Task(format!("could not wait for Ctrl+C: {error}"))
                    })?;
                    false
                }
            }
        };
        if completed {
            let worker = {
                let mut workers = self.workers.lock().await;
                kind.slot(&mut workers).take()
            };
            if let Some(worker) = worker {
                self.database
                    .remove_worker_heartbeat(kind.key().to_owned(), worker.instance_id)
                    .await?;
                self.record_activity("INFO", format!("Stopped {}", kind.label()))
                    .await;
            }
            if let Some(error) = worker_error {
                return Err(MonitorError::Task(format!(
                    "{} stopped with an error: {error}",
                    kind.label()
                )));
            }
        } else {
            self.stop_worker(kind).await?;
        }
        Ok(())
    }

    async fn start_worker<F, Fut>(
        &self,
        kind: WorkerKind,
        interval_seconds: u64,
        spawn: F,
    ) -> Result<WorkerStatus>
    where
        F: FnOnce(AppState, watch::Receiver<bool>) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        let mut workers = self.workers.lock().await;
        let slot = kind.slot(&mut workers);
        if let Some(worker) = slot.as_ref().filter(|worker| !worker.task.is_finished()) {
            let statuses = self.database.worker_statuses().await?;
            return Ok(statuses
                .get(kind.key())
                .cloned()
                .unwrap_or_else(|| WorkerStatus {
                    running: true,
                    interval_seconds: Some(worker.interval_seconds),
                    instance_id: Some(worker.instance_id.clone()),
                    process_id: Some(std::process::id()),
                    controller: Some(self.worker_controller.to_owned()),
                    ..WorkerStatus::default()
                }));
        }
        if let Some(stale) = slot.take() {
            let _ = stale.cancel.send(true);
            stale.task.abort();
            self.database
                .remove_worker_heartbeat(kind.key().to_owned(), stale.instance_id)
                .await?;
        }

        let instance_id = Uuid::new_v4().to_string();
        let process_id = std::process::id();
        let worker_kind = kind.key().to_owned();
        let claimed = self
            .database
            .claim_worker_heartbeat(
                worker_kind.clone(),
                instance_id.clone(),
                process_id,
                interval_seconds,
                self.worker_controller.to_owned(),
                WORKER_HEARTBEAT_LEASE_SECONDS,
            )
            .await?;
        if !claimed {
            return Err(MonitorError::WorkerAlreadyRunning(kind.label().to_owned()));
        }
        let (cancel, receiver) = watch::channel(false);
        let worker_state = self.clone();
        let heartbeat_state = self.clone();
        let controller = self.worker_controller.to_owned();
        let heartbeat_instance = instance_id.clone();
        let heartbeat_kind = worker_kind.clone();
        let task = tokio::spawn(async move {
            let worker = spawn(worker_state, receiver);
            tokio::pin!(worker);
            let mut heartbeat = time::interval(Duration::from_secs(WORKER_HEARTBEAT_SECONDS));
            heartbeat.set_missed_tick_behavior(MissedTickBehavior::Skip);
            loop {
                tokio::select! {
                    _ = &mut worker => break,
                    _ = heartbeat.tick() => {
                        match heartbeat_state.database.refresh_worker_heartbeat(
                            heartbeat_kind.clone(),
                            heartbeat_instance.clone(),
                            process_id,
                            interval_seconds,
                            controller.clone(),
                            WORKER_HEARTBEAT_LEASE_SECONDS,
                        ).await {
                            Ok(true) => {}
                            Ok(false) => {
                                eprintln!("{} worker lease was lost", kind.label());
                                break;
                            }
                            Err(error) => {
                                eprintln!("Could not refresh {} heartbeat: {error}", kind.label());
                                break;
                            }
                        }
                    }
                }
            }
            if let Err(error) = heartbeat_state
                .database
                .remove_worker_heartbeat(heartbeat_kind, heartbeat_instance)
                .await
            {
                eprintln!("Could not remove {} heartbeat: {error}", kind.label());
            }
        });
        *slot = Some(ManagedWorker {
            interval_seconds,
            instance_id: instance_id.clone(),
            cancel,
            task,
        });
        drop(workers);

        self.record_activity(
            "INFO",
            format!("Started {} (every {interval_seconds}s)", kind.label()),
        )
        .await;
        let now_epoch = chrono::Utc::now().timestamp();
        let now_text = chrono::DateTime::<chrono::Utc>::from_timestamp(now_epoch, 0)
            .map(|timestamp| timestamp.to_rfc3339());
        let expires_text = chrono::DateTime::<chrono::Utc>::from_timestamp(
            now_epoch + WORKER_HEARTBEAT_LEASE_SECONDS as i64,
            0,
        )
        .map(|timestamp| timestamp.to_rfc3339());
        Ok(WorkerStatus {
            running: true,
            interval_seconds: Some(interval_seconds),
            instance_id: Some(instance_id),
            process_id: Some(process_id),
            controller: Some(self.worker_controller.to_owned()),
            last_heartbeat_at: now_text,
            expires_at: expires_text,
        })
    }

    async fn stop_worker(&self, kind: WorkerKind) -> Result<bool> {
        let worker = {
            let mut workers = self.workers.lock().await;
            kind.slot(&mut workers).take()
        };
        let Some(worker) = worker else {
            return Ok(false);
        };

        let _ = worker.cancel.send(true);
        let join_result = worker.task.await;
        let remove_result = self
            .database
            .remove_worker_heartbeat(kind.key().to_owned(), worker.instance_id)
            .await;
        join_result.map_err(|error| {
            MonitorError::Task(format!("{} stopped with an error: {error}", kind.label()))
        })?;
        remove_result?;
        self.record_activity("INFO", format!("Stopped {}", kind.label()))
            .await;
        Ok(true)
    }

    async fn fetch_loop(&self, interval_seconds: u64, mut receiver: watch::Receiver<bool>) {
        loop {
            tokio::select! {
                cancelled = cancellation_requested(&mut receiver) => {
                    if cancelled {
                        break;
                    }
                }
                result = self.poll_once() => {
                    if let Err(error) = result {
                        self.record_activity("ERROR", format!("Polling cycle failed: {error}")).await;
                    }
                }
            }

            if wait_or_cancel(interval_seconds, &mut receiver).await {
                break;
            }
        }
    }

    async fn alert_loop(
        &self,
        interval_seconds: u64,
        batch_size: u32,
        mut receiver: watch::Receiver<bool>,
    ) {
        loop {
            tokio::select! {
                cancelled = cancellation_requested(&mut receiver) => {
                    if cancelled {
                        break;
                    }
                }
                result = self.check_alerts_once(batch_size) => {
                    match result {
                        Ok(run) => {
                            if run.checked > 0 {
                                self.record_activity(
                                    "INFO",
                                    format!("Urgency checker reviewed {} articles", run.checked),
                                ).await;
                            }
                            for alert in run.raised {
                                self.record_activity(
                                    "ALERT",
                                    format!(
                                        "[{}/10] [{}] {} — {}",
                                        alert.urgency,
                                        alert.source.to_uppercase(),
                                        alert.title,
                                        alert.reason
                                    ),
                                ).await;
                            }
                        }
                        Err(error) => {
                            let stop = matches!(error, MonitorError::AiBudgetExceeded(_));
                            self.record_activity(
                                "ERROR",
                                format!("Urgency check failed: {error}"),
                            ).await;
                            if stop {
                                break;
                            }
                        },
                    }
                }
            }

            if wait_or_cancel(interval_seconds, &mut receiver).await {
                break;
            }
        }
    }

    async fn sentiment_loop(
        &self,
        interval_seconds: u64,
        batch_size: u32,
        mut receiver: watch::Receiver<bool>,
    ) {
        loop {
            tokio::select! {
                cancelled = cancellation_requested(&mut receiver) => {
                    if cancelled {
                        break;
                    }
                }
                result = self.analyze(batch_size, None, false) => {
                    if let Err(error) = result {
                        let stop = matches!(error, MonitorError::AiBudgetExceeded(_));
                        self.record_activity(
                            "ERROR",
                            format!("Continuous sentiment analysis failed: {error}"),
                        ).await;
                        if stop {
                            break;
                        }
                    }
                }
            }

            if wait_or_cancel(interval_seconds, &mut receiver).await {
                break;
            }
        }
    }

    async fn agent_loop(
        &self,
        interval_seconds: u64,
        analysis_batch: u32,
        alert_batch: u32,
        mut receiver: watch::Receiver<bool>,
    ) {
        loop {
            tokio::select! {
                cancelled = cancellation_requested(&mut receiver) => {
                    if cancelled {
                        break;
                    }
                }
                result = self.agent_once(analysis_batch, alert_batch) => {
                    if let Err(error) = result {
                        let stop = matches!(error, MonitorError::AiBudgetExceeded(_)
                            | MonitorError::AiNotConfigured);
                        self.record_activity("ERROR", format!("Agent cycle failed: {error}")).await;
                        if stop {
                            break;
                        }
                    }
                }
            }
            if wait_or_cancel(interval_seconds, &mut receiver).await {
                break;
            }
        }
    }

    pub async fn check_alerts_once(&self, batch_size: u32) -> Result<AlertRun> {
        let config = self.ai_config()?;
        ai::check_pending_alerts(&self.database, &self.client, config, batch_size).await
    }

    fn ai_config(&self) -> Result<&AiConfig> {
        self.config.ai.as_ref().ok_or(MonitorError::AiNotConfigured)
    }

    pub(crate) async fn record_activity(&self, level: &str, message: String) {
        eprintln!("[{level}] {message}");
        if let Err(error) = self
            .database
            .append_activity(level.to_owned(), message)
            .await
        {
            eprintln!("Could not persist News Monitor activity: {error}");
        }
    }
}

async fn cancellation_requested(receiver: &mut watch::Receiver<bool>) -> bool {
    if *receiver.borrow() {
        return true;
    }
    receiver.changed().await.is_err() || *receiver.borrow()
}

async fn wait_or_cancel(seconds: u64, receiver: &mut watch::Receiver<bool>) -> bool {
    tokio::select! {
        _ = tokio::time::sleep(Duration::from_secs(seconds)) => false,
        cancelled = cancellation_requested(receiver) => cancelled,
    }
}
