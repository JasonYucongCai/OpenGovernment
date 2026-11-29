use std::{
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use axum::{Json, Router, extract::State, routing::post};
use iws_news_monitor::{
    AppConfig, AppState, Database,
    config::build_http_client,
    models::{IncomingArticle, NewsSource},
};
use serde_json::{Value, json};
use tokio::net::TcpListener;

async fn mock_completion(
    State(requests): State<Arc<AtomicUsize>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    requests.fetch_add(1, Ordering::SeqCst);
    let system = body["messages"][0]["content"].as_str().unwrap_or_default();
    let user = body["messages"][1]["content"].as_str().unwrap_or_default();
    let payload: Value = user
        .split_once('\n')
        .and_then(|(_, data)| serde_json::from_str(data).ok())
        .unwrap_or_else(|| json!({"articles": []}));
    if system.contains("careful deep-dive") {
        let article = &payload["article"];
        return Json(json!({
            "choices": [{
                "message": {
                    "content": json!({"article": {
                        "id": article["id"],
                        "summary": "The council approved a new safety plan. Officials said funding begins next month.",
                        "sentiment": "neutral",
                        "key_entities": ["City Council"],
                        "themes": ["public safety", "local funding"],
                        "bias_assessment": "The article attributes the key claim to named officials."
                    }}).to_string()
                }
            }],
            "usage": {"prompt_tokens": 64, "completion_tokens": 32}
        }));
    }
    let articles = payload["articles"].as_array().cloned().unwrap_or_default();
    let results = articles
        .into_iter()
        .map(|article| {
            let id = article["id"].clone();
            if system.contains("classify news articles") {
                json!({
                    "id": id,
                    "summary": "A verified-shape test summary.",
                    "sentiment": "neutral",
                    "topics": "public affairs, policy"
                })
            } else {
                let urgency = if article["headline"]
                    .as_str()
                    .is_some_and(|headline| headline.contains("below fixed high-alert threshold"))
                {
                    6
                } else {
                    8
                };
                json!({
                    "id": id,
                    "urgency": urgency,
                    "reason": "The mock marks this record as high urgency."
                })
            }
        })
        .collect::<Vec<_>>();
    Json(json!({
        "choices": [{
            "message": {
                "content": json!({"articles": results}).to_string()
            }
        }],
        "usage": {"prompt_tokens": 64, "completion_tokens": 32}
    }))
}

async fn start_mock_provider() -> (String, Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
    let requests = Arc::new(AtomicUsize::new(0));
    let app = Router::new()
        .route("/chat/completions", post(mock_completion))
        .with_state(requests.clone());
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock provider");
    let address = listener.local_addr().expect("mock provider address");
    let task = tokio::spawn(async move {
        axum::serve(listener, app)
            .await
            .expect("mock provider server");
    });
    (format!("http://{address}"), requests, task)
}

#[tokio::test]
async fn independent_agent_process_analyzes_and_triages_new_articles() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database_path = directory.path().join("news.sqlite3");
    let database = Database::new(database_path.clone());
    database.initialize().await.expect("initialize database");
    database
        .insert_articles(vec![IncomingArticle {
            source: NewsSource::Npr,
            title: "Public policy article for the independent agent".to_owned(),
            url: "https://www.npr.org/sections/news/agent-test".to_owned(),
            published_at: None,
            snippet: Some("Test context for analysis.".to_owned()),
        }])
        .await
        .expect("insert fixture article");

    let (base_url, request_count, provider_task) = start_mock_provider().await;
    let executable = env!("CARGO_BIN_EXE_iws-news-monitor").to_owned();
    let child_database_path = database_path.clone();
    let child_base_url = base_url.clone();
    let output = tokio::task::spawn_blocking(move || {
        Command::new(executable)
            .args([
                "agent",
                "--once",
                "--analysis-batch",
                "5",
                "--alert-batch",
                "3",
            ])
            .env("IWS_NEWS_DB", child_database_path)
            .env("DEEPSEEK_API_KEY", "test-key")
            .env("DEEPSEEK_BASE_URL", child_base_url)
            .env("IWS_NEWS_AI_MAX_CALLS_PER_DAY", "10")
            .env("NO_PROXY", "127.0.0.1,localhost")
            .env("no_proxy", "127.0.0.1,localhost")
            .output()
    })
    .await
    .expect("wait for independent agent process")
    .expect("launch independent agent process");
    provider_task.abort();

    assert!(
        output.status.success(),
        "agent process failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(request_count.load(Ordering::SeqCst), 2);

    let stats = database.stats().await.expect("database stats");
    assert_eq!(stats.ai_calls_today, 2);
    assert_eq!(stats.agent_runs_today, 1);
    assert_eq!(stats.analyzed_articles, 1);
    assert_eq!(stats.high_alerts, 1);

    let article = database
        .list_articles(1, None)
        .await
        .expect("article list")
        .remove(0);
    assert_eq!(
        article.ai_summary.as_deref(),
        Some("A verified-shape test summary.")
    );
    assert_eq!(article.alert_urgency, Some(8));

    let runs = database
        .recent_agent_runs(5)
        .await
        .expect("persistent agent audit");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].status, "completed");
    assert_eq!(runs[0].analyzed, 1);
    assert_eq!(runs[0].alerts_checked, 1);
    assert_eq!(runs[0].high_alerts, 1);
}

#[tokio::test]
async fn independent_alert_process_persists_urgency_without_running_sentiment() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database_path = directory.path().join("alerts.sqlite3");
    let database = Database::new(database_path.clone());
    database.initialize().await.expect("initialize database");
    database
        .insert_articles(vec![IncomingArticle {
            source: NewsSource::Bbc,
            title: "Headline for the separate urgency-only process".to_owned(),
            url: "https://www.bbc.com/news/articles/alert-test".to_owned(),
            published_at: None,
            snippet: None,
        }])
        .await
        .expect("insert fixture article");

    let (base_url, request_count, provider_task) = start_mock_provider().await;
    let executable = env!("CARGO_BIN_EXE_iws-news-monitor").to_owned();
    let child_database_path = database_path.clone();
    let child_base_url = base_url.clone();
    let output = tokio::task::spawn_blocking(move || {
        Command::new(executable)
            .args(["alerts", "--once", "--batch", "3"])
            .env("IWS_NEWS_DB", child_database_path)
            .env("DEEPSEEK_API_KEY", "test-key")
            .env("DEEPSEEK_BASE_URL", child_base_url)
            .env("IWS_NEWS_AI_MAX_CALLS_PER_DAY", "10")
            .env("NO_PROXY", "127.0.0.1,localhost")
            .env("no_proxy", "127.0.0.1,localhost")
            .output()
    })
    .await
    .expect("wait for independent alert process")
    .expect("launch independent alert process");
    provider_task.abort();

    assert!(
        output.status.success(),
        "alert process failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(request_count.load(Ordering::SeqCst), 1);

    let stats = database.stats().await.expect("database stats");
    assert_eq!(stats.ai_calls_today, 1);
    assert_eq!(stats.analyzed_articles, 0);
    assert_eq!(stats.high_alerts, 1);
    let article = database
        .list_alerts(5)
        .await
        .expect("persisted urgency alert")
        .remove(0);
    assert_eq!(article.alert_urgency, Some(8));
    assert_eq!(
        article.alert_reason.as_deref(),
        Some("The mock marks this record as high urgency.")
    );
}

#[tokio::test]
async fn fixed_high_alert_threshold_matches_run_list_and_database_metric() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database_path = directory.path().join("fixed-threshold.sqlite3");
    let database = Database::new(database_path.clone());
    database.initialize().await.expect("initialize database");
    database
        .insert_articles(vec![IncomingArticle {
            source: NewsSource::Bbc,
            title: "Headline below fixed high-alert threshold".to_owned(),
            url: "https://www.bbc.com/news/articles/below-fixed-alert".to_owned(),
            published_at: None,
            snippet: None,
        }])
        .await
        .expect("insert fixture article");

    let (base_url, request_count, provider_task) = start_mock_provider().await;
    let executable = env!("CARGO_BIN_EXE_iws-news-monitor").to_owned();
    let child_database_path = database_path.clone();
    let child_base_url = base_url.clone();
    let output = tokio::task::spawn_blocking(move || {
        Command::new(executable)
            .args(["alerts", "--once", "--batch", "3"])
            .env("IWS_NEWS_DB", child_database_path)
            .env("DEEPSEEK_API_KEY", "test-key")
            .env("DEEPSEEK_BASE_URL", child_base_url)
            .env("IWS_NEWS_AI_MAX_CALLS_PER_DAY", "10")
            .env("NO_PROXY", "127.0.0.1,localhost")
            .env("no_proxy", "127.0.0.1,localhost")
            .output()
    })
    .await
    .expect("wait for fixed-threshold alert process")
    .expect("launch fixed-threshold alert process");
    provider_task.abort();

    assert!(
        output.status.success(),
        "alert process failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(request_count.load(Ordering::SeqCst), 1);
    let result: Value = serde_json::from_slice(&output.stdout).expect("alert result JSON");
    assert_eq!(result["checked"], 1);
    assert!(result["raised"].as_array().is_some_and(Vec::is_empty));

    let article = database
        .list_articles(1, None)
        .await
        .expect("read scored article")
        .remove(0);
    assert_eq!(article.alert_urgency, Some(6));
    assert!(
        database
            .list_alerts(50)
            .await
            .expect("high alert list")
            .is_empty()
    );
    assert_eq!(
        database.stats().await.expect("database stats").high_alerts,
        0
    );
}

#[tokio::test]
async fn independent_deep_dive_process_persists_rich_and_standard_analysis() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database_path = directory.path().join("deep-dive.sqlite3");
    let database = Database::new(database_path.clone());
    database.initialize().await.expect("initialize database");
    database
        .insert_articles(vec![IncomingArticle {
            source: NewsSource::Npr,
            title: "Headline for the deep-dive process".to_owned(),
            url: "https://www.npr.org/sections/news/deep-dive-process".to_owned(),
            published_at: None,
            snippet: Some("Short article snippet.".to_owned()),
        }])
        .await
        .expect("insert fixture article");
    let article_id = database
        .list_articles(1, None)
        .await
        .expect("load fixture")
        .remove(0)
        .id;
    database
        .save_body(article_id, "Captured full article text. ".repeat(20))
        .await
        .expect("save article body");

    let (base_url, request_count, provider_task) = start_mock_provider().await;
    let executable = env!("CARGO_BIN_EXE_iws-news-monitor").to_owned();
    let child_database_path = database_path.clone();
    let child_base_url = base_url.clone();
    let article_id_arg = article_id.to_string();
    let output = tokio::task::spawn_blocking(move || {
        Command::new(executable)
            .args(["deep-dive", "--article-id", &article_id_arg])
            .env("IWS_NEWS_DB", child_database_path)
            .env("DEEPSEEK_API_KEY", "test-key")
            .env("DEEPSEEK_BASE_URL", child_base_url)
            .env("IWS_NEWS_AI_MAX_CALLS_PER_DAY", "10")
            .env("NO_PROXY", "127.0.0.1,localhost")
            .env("no_proxy", "127.0.0.1,localhost")
            .output()
    })
    .await
    .expect("wait for independent deep-dive process")
    .expect("launch independent deep-dive process");
    provider_task.abort();

    assert!(
        output.status.success(),
        "deep-dive process failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(request_count.load(Ordering::SeqCst), 1);
    let response: Value =
        serde_json::from_slice(&output.stdout).expect("deep-dive process output is JSON");
    assert_eq!(response["article_id"], article_id);
    assert_eq!(response["key_entities"][0], "City Council");
    assert_eq!(response["themes"][1], "local funding");

    let article = database
        .list_articles(1, None)
        .await
        .expect("read deeply analyzed article")
        .remove(0);
    assert_eq!(
        article.ai_summary.as_deref(),
        Some("The council approved a new safety plan. Officials said funding begins next month.")
    );
    assert_eq!(article.ai_sentiment.as_deref(), Some("neutral"));
    assert_eq!(
        article.ai_topics.as_deref(),
        Some("public safety, local funding")
    );
    assert_eq!(database.stats().await.expect("stats").ai_calls_today, 1);
    let saved = database
        .recent_deep_dives(5)
        .await
        .expect("deep dive history");
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].article_id, article_id);
    assert_eq!(
        saved[0].bias_assessment,
        "The article attributes the key claim to named officials."
    );
}

#[tokio::test]
async fn deep_dive_shares_sentiment_lease_and_makes_no_duplicate_provider_call() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database_path = directory.path().join("deep-dive-lease.sqlite3");
    let database = Database::new(database_path.clone());
    database.initialize().await.expect("initialize database");
    database
        .insert_articles(vec![IncomingArticle {
            source: NewsSource::Npr,
            title: "Headline for the shared sentiment lease".to_owned(),
            url: "https://www.npr.org/sections/news/deep-dive-lease".to_owned(),
            published_at: None,
            snippet: None,
        }])
        .await
        .expect("insert fixture article");
    let article_id = database
        .list_articles(1, None)
        .await
        .expect("load fixture")
        .remove(0)
        .id;
    database
        .save_body(article_id, "Captured article body. ".repeat(20))
        .await
        .expect("save article body");
    assert!(
        database
            .acquire_work_lease("sentiment".to_owned(), "analyzer-test".to_owned(), 180)
            .await
            .expect("reserve sentiment lease")
    );

    let (base_url, request_count, provider_task) = start_mock_provider().await;
    let executable = env!("CARGO_BIN_EXE_iws-news-monitor").to_owned();
    let child_database_path = database_path.clone();
    let child_base_url = base_url.clone();
    let article_id_arg = article_id.to_string();
    let output = tokio::task::spawn_blocking(move || {
        Command::new(executable)
            .args(["deep-dive", "--article-id", &article_id_arg])
            .env("IWS_NEWS_DB", child_database_path)
            .env("DEEPSEEK_API_KEY", "test-key")
            .env("DEEPSEEK_BASE_URL", child_base_url)
            .env("IWS_NEWS_AI_MAX_CALLS_PER_DAY", "10")
            .env("NO_PROXY", "127.0.0.1,localhost")
            .env("no_proxy", "127.0.0.1,localhost")
            .output()
    })
    .await
    .expect("wait for concurrent deep-dive process")
    .expect("launch concurrent deep-dive process");
    database
        .release_work_lease("sentiment".to_owned(), "analyzer-test".to_owned())
        .await
        .expect("release sentiment lease");
    provider_task.abort();

    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("deep-dive analysis is already running")
    );
    assert_eq!(request_count.load(Ordering::SeqCst), 0);
    assert_eq!(
        database
            .stats()
            .await
            .expect("database stats")
            .ai_calls_today,
        0
    );
    assert!(
        database
            .deep_dive_candidate(Some(article_id))
            .await
            .expect("pending article")
            .is_some()
    );
}

#[tokio::test]
async fn analyze_dry_run_previews_pending_rows_without_provider_or_mutation() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database_path = directory.path().join("dry-run.sqlite3");
    let database = Database::new(database_path.clone());
    database.initialize().await.expect("initialize database");
    database
        .insert_articles(vec![IncomingArticle {
            source: NewsSource::Bbc,
            title: "Headline for a no-call analysis preview".to_owned(),
            url: "https://www.bbc.com/news/articles/dry-run".to_owned(),
            published_at: None,
            snippet: Some("Preview-only context.".to_owned()),
        }])
        .await
        .expect("insert fixture article");

    let executable = env!("CARGO_BIN_EXE_iws-news-monitor").to_owned();
    let output = tokio::task::spawn_blocking(move || {
        Command::new(executable)
            .args(["analyze", "--dry-run", "--batch", "1"])
            .env("IWS_NEWS_DB", database_path)
            .env_remove("DEEPSEEK_API_KEY")
            .output()
    })
    .await
    .expect("wait for dry-run process")
    .expect("launch dry-run process");

    assert!(
        output.status.success(),
        "dry-run process failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let preview: Value = serde_json::from_slice(&output.stdout).expect("preview is JSON");
    assert_eq!(preview["selected"], 1);
    assert_eq!(preview["include_body"], false);
    assert_eq!(
        preview["items"][0]["title"],
        "Headline for a no-call analysis preview"
    );
    let stats = database.stats().await.expect("read unchanged database");
    assert_eq!(stats.ai_calls_today, 0);
    assert_eq!(stats.pending_analysis, 1);
}

#[tokio::test]
async fn server_status_observes_an_independent_cli_worker() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database_path = directory.path().join("worker-status.sqlite3");
    let database = Database::new(database_path.clone());
    database.initialize().await.expect("initialize database");
    let executable = env!("CARGO_BIN_EXE_iws-news-monitor").to_owned();
    let mut child = Command::new(executable)
        .args(["agent", "--interval", "30"])
        .env("IWS_NEWS_DB", &database_path)
        .env("DEEPSEEK_API_KEY", "test-key")
        .env("IWS_NEWS_AI_MAX_CALLS_PER_DAY", "0")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch independent agent process");

    let observer = AppState::new(
        AppConfig {
            database_path: database_path.clone(),
            bind_address: "127.0.0.1:0".parse().unwrap(),
            ai: None,
        },
        Database::new(database_path),
        build_http_client().expect("build HTTP client"),
    );
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(8);
    let status = loop {
        let current = observer.status().await.expect("server status");
        if current.agent.running {
            break current.agent;
        }
        if let Some(exit) = child.try_wait().expect("check agent process") {
            panic!("agent exited before status was visible: {exit}");
        }
        if tokio::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("independent agent heartbeat was not visible before timeout");
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    };

    assert!(status.running);
    assert_eq!(status.controller.as_deref(), Some("cli"));
    assert_eq!(status.process_id, Some(child.id()));
    assert_eq!(status.interval_seconds, Some(30));
    assert!(status.last_heartbeat_at.is_some());
    assert!(status.expires_at.is_some());

    child.kill().expect("stop independent agent process");
    child.wait().expect("reap independent agent process");
}

#[tokio::test]
async fn analyze_interval_process_exits_when_budget_stops_its_worker() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database_path = directory.path().join("analyze-budget.sqlite3");
    let database = Database::new(database_path.clone());
    database.initialize().await.expect("initialize database");
    database
        .insert_articles(vec![IncomingArticle {
            source: NewsSource::Bbc,
            title: "Headline for budget-stop worker supervision".to_owned(),
            url: "https://www.bbc.com/news/articles/analyze-budget-stop".to_owned(),
            published_at: None,
            snippet: Some("Pending article requiring analysis.".to_owned()),
        }])
        .await
        .expect("insert pending article");

    let executable = env!("CARGO_BIN_EXE_iws-news-monitor").to_owned();
    let mut child = Command::new(executable)
        .args(["analyze", "--interval", "5", "--batch", "1"])
        .env("IWS_NEWS_DB", &database_path)
        .env("DEEPSEEK_API_KEY", "test-key")
        .env("IWS_NEWS_AI_MAX_CALLS_PER_DAY", "0")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("launch continuous analyzer process");
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(8);
    let exit = loop {
        if let Some(exit) = child.try_wait().expect("check analyzer process") {
            break exit;
        }
        if tokio::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("analyze --interval waited after its worker exhausted the budget");
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    };
    let output = child
        .wait_with_output()
        .expect("collect analyzer process output");
    assert!(
        exit.success(),
        "continuous analyzer exited with {exit}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        database
            .stats()
            .await
            .expect("database stats")
            .ai_calls_today,
        0
    );
    assert!(
        database
            .worker_statuses()
            .await
            .expect("worker status")
            .is_empty()
    );
}

#[test]
fn independent_agent_process_fails_explicitly_without_provider_configuration() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database_path = directory.path().join("news.sqlite3");
    let output = Command::new(env!("CARGO_BIN_EXE_iws-news-monitor"))
        .args(["agent", "--once"])
        .env("IWS_NEWS_DB", &database_path)
        .env_remove("DEEPSEEK_API_KEY")
        .output()
        .expect("launch agent process");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("DEEPSEEK_API_KEY"));
}
