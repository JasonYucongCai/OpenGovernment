use std::collections::HashMap;

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Form, Path, Query, State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use chrono::Utc;
use news_monitor_representation::{
    ActivityView, AgentRunView, AlertView, ArticleBodyView, ArticleView, DashboardCounts,
    DashboardSnapshot, DeepDiveView, HourlyCountView, NamedCountView, SourceView, WorkerView,
    render_article_body_page, render_dashboard, render_error_page,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use uuid::Uuid;

use crate::{
    Result,
    app::AppState,
    charts,
    error::MonitorError,
    executor::{self, ExecutionFailure},
    models::{ArticleSort, Command, CommandData, NewsSource, Operation},
};

pub async fn serve(state: AppState) -> Result<()> {
    let address = state.config.bind_address;
    let listener = TcpListener::bind(address).await?;
    let local_address = listener.local_addr()?;
    println!("IWS News Monitor listening at http://{local_address}");
    println!("The service binds to the configured address; loopback is recommended.");

    let app = Router::new()
        .route("/", get(dashboard))
        .route("/health", get(health))
        .route("/api/v1/charts/sentiment.svg", get(sentiment_chart))
        .route("/api/v1/charts/topics.svg", get(topic_chart))
        .route("/api/v1/charts/hourly.svg", get(hourly_chart))
        .route("/api/v1/charts/keywords.svg", get(keyword_chart))
        .route("/api/v1/execute", post(execute))
        .route("/api/v1/fetch/start", post(start_fetch))
        .route("/api/v1/fetch/stop", post(stop_fetch))
        .route("/api/v1/fetch/once", post(fetch_once))
        .route("/api/v1/alerts/start", post(start_alerts))
        .route("/api/v1/alerts/stop", post(stop_alerts))
        .route("/api/v1/analysis/run", post(analyze_pending))
        .route("/api/v1/sentiment/start", post(start_sentiment))
        .route("/api/v1/sentiment/stop", post(stop_sentiment))
        .route("/api/v1/alerts/check", post(check_alerts))
        .route("/api/v1/agent/run", post(run_agent_once))
        .route("/api/v1/agent/start", post(start_agent))
        .route("/api/v1/agent/stop", post(stop_agent))
        .route("/api/v1/articles/{article_id}/body", get(article_body))
        .route("/api/v1/articles/deep-dive", post(deep_dive_article))
        .route("/api/v1/export/csv", get(export_csv))
        .layer(DefaultBodyLimit::max(64 * 1024))
        .with_state(state.clone());

    let server_result = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(MonitorError::Io);
    state.stop_all_workers().await?;
    server_result
}

pub async fn render_dashboard_representation(state: &AppState) -> Result<String> {
    let snapshot = dashboard_snapshot(state, DashboardQuery::default()).await?;
    Ok(render_dashboard(&snapshot))
}

#[derive(Debug, Default, Deserialize)]
struct DashboardQuery {
    q: Option<String>,
    source: Option<String>,
    sort: Option<String>,
    page: Option<u32>,
}

#[derive(Debug, Default, Deserialize)]
struct ExportQuery {
    source: Option<String>,
    limit: Option<u32>,
    offset: Option<u64>,
}

async fn dashboard(State(state): State<AppState>, Query(query): Query<DashboardQuery>) -> Response {
    match dashboard_snapshot(&state, query).await {
        Ok(snapshot) => html_response(render_dashboard(&snapshot), StatusCode::OK),
        Err(error) => {
            eprintln!("Could not render news monitor dashboard: {error}");
            let status = match &error {
                MonitorError::Validation(_) => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            html_response(render_error_page(&error.to_string()), status)
        }
    }
}

fn html_response(contents: String, status: StatusCode) -> Response {
    let mut response = Html(contents).into_response();
    *response.status_mut() = status;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response.headers_mut().insert(
        header::HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(
            "default-src 'none'; img-src 'self'; style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'",
        ),
    );
    response
}

async fn sentiment_chart(State(state): State<AppState>) -> Response {
    match state.analytics().await {
        Ok(analytics) => svg_response(charts::sentiment_svg(&analytics), StatusCode::OK),
        Err(error) => {
            eprintln!("Could not render sentiment chart: {error}");
            svg_response(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" viewBox=\"0 0 640 80\"><text x=\"12\" y=\"38\">Sentiment data unavailable</text></svg>".to_owned(),
                StatusCode::SERVICE_UNAVAILABLE,
            )
        }
    }
}

async fn topic_chart(State(state): State<AppState>) -> Response {
    match state.analytics().await {
        Ok(analytics) => svg_response(charts::topics_svg(&analytics), StatusCode::OK),
        Err(error) => {
            eprintln!("Could not render topic chart: {error}");
            svg_response(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" viewBox=\"0 0 640 80\"><text x=\"12\" y=\"38\">Topic data unavailable</text></svg>".to_owned(),
                StatusCode::SERVICE_UNAVAILABLE,
            )
        }
    }
}

async fn hourly_chart(State(state): State<AppState>) -> Response {
    match state.analytics().await {
        Ok(analytics) => svg_response(charts::hourly_svg(&analytics), StatusCode::OK),
        Err(error) => {
            eprintln!("Could not render hourly chart: {error}");
            svg_response(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" viewBox=\"0 0 760 48\"><text x=\"12\" y=\"28\">Hourly data unavailable</text></svg>".to_owned(),
                StatusCode::SERVICE_UNAVAILABLE,
            )
        }
    }
}

async fn keyword_chart(State(state): State<AppState>) -> Response {
    match state.analytics().await {
        Ok(analytics) => svg_response(charts::keywords_svg(&analytics), StatusCode::OK),
        Err(error) => {
            eprintln!("Could not render keyword chart: {error}");
            svg_response(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" viewBox=\"0 0 760 48\"><text x=\"12\" y=\"28\">Keyword data unavailable</text></svg>".to_owned(),
                StatusCode::SERVICE_UNAVAILABLE,
            )
        }
    }
}

fn svg_response(contents: String, status: StatusCode) -> Response {
    let mut response = Response::new(Body::from(contents));
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("image/svg+xml"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

async fn dashboard_snapshot(state: &AppState, query: DashboardQuery) -> Result<DashboardSnapshot> {
    let status = state.status().await?;
    let analytics = state.analytics().await?;
    let search_query = query.q.unwrap_or_default().trim().to_owned();
    if search_query.chars().count() > 120 {
        return Err(MonitorError::Validation(
            "dashboard search must be 120 characters or fewer".to_owned(),
        ));
    }
    let source_filter = match query.source.as_deref().filter(|value| !value.is_empty()) {
        Some(source) => Some(NewsSource::from_id(source).ok_or_else(|| {
            MonitorError::Validation("dashboard source must be npr, bbc, or cnn".to_owned())
        })?),
        None => None,
    };
    let sort = ArticleSort::from_query(query.sort.as_deref())?;
    let requested_page = query.page.unwrap_or(1).max(1);
    let mut page_data = state
        .database
        .list_articles_page(
            30,
            source_filter,
            search_query.clone(),
            sort,
            requested_page,
        )
        .await?;
    let page_count = ((page_data.total + 29) / 30).max(1) as u32;
    let page = requested_page.min(page_count);
    if page != requested_page {
        page_data = state
            .database
            .list_articles_page(30, source_filter, search_query.clone(), sort, page)
            .await?;
    }
    let alerts = state.database.list_alerts(50).await?;
    let all_activity = state.activity(100).await?;
    let activity = all_activity.iter().take(15).cloned().collect::<Vec<_>>();
    let agent_runs = state.database.recent_agent_runs(8).await?;
    let deep_dives = state.database.recent_deep_dives(8).await?;
    let source_counts = status
        .database
        .by_source
        .iter()
        .map(|entry| (entry.source.clone(), entry.count))
        .collect::<HashMap<_, _>>();
    let mut source_events = HashMap::<String, (String, Option<String>)>::new();
    for event in &all_activity {
        let upper = event.message.to_ascii_uppercase();
        for (source_id, display_name) in [("npr", "NPR"), ("bbc", "BBC"), ("cnn", "CNN")] {
            if source_events.contains_key(source_id) {
                continue;
            }
            if upper.starts_with(&format!("{display_name} FETCH FAILED:")) {
                source_events.insert(
                    source_id.to_owned(),
                    ("error".to_owned(), Some(event.message.clone())),
                );
            } else if upper.starts_with(&format!("{display_name} FETCHED ")) {
                source_events.insert(source_id.to_owned(), ("available".to_owned(), None));
            }
        }
    }
    let mut service_modes = Vec::new();
    if status.fetcher.running {
        service_modes.push(format!(
            "polling every {}s",
            status.fetcher.interval_seconds.unwrap_or_default()
        ));
    }
    if status.high_alert_checker.running {
        service_modes.push(format!(
            "alerts every {}s",
            status
                .high_alert_checker
                .interval_seconds
                .unwrap_or_default()
        ));
    }
    if status.sentiment_analyzer.running {
        service_modes.push(format!(
            "analysis every {}s",
            status
                .sentiment_analyzer
                .interval_seconds
                .unwrap_or_default()
        ));
    }
    if status.agent.running {
        service_modes.push(format!(
            "agent every {}s",
            status.agent.interval_seconds.unwrap_or_default()
        ));
    }
    let service_state = if service_modes.is_empty() {
        "ready".to_owned()
    } else {
        service_modes.join(" · ")
    };

    Ok(DashboardSnapshot {
        generated_at: Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string(),
        node_id: "iws.arsenal.news_monitor".to_owned(),
        service_state,
        database_path: state.config.database_path.display().to_string(),
        ai_configured: status.ai_configured,
        ai_model: status.ai_model.clone(),
        ai_max_calls_per_day: status.ai_max_calls_per_day,
        counts: DashboardCounts {
            total_articles: status.database.total_articles,
            articles_with_body: status.database.articles_with_body,
            analyzed_articles: status.database.analyzed_articles,
            pending_analysis: status.database.pending_analysis,
            pending_alerts: status.database.pending_alerts,
            high_alerts: status.database.high_alerts,
            ai_calls_today: status.database.ai_calls_today,
            agent_runs_today: status.database.agent_runs_today,
        },
        fetcher: WorkerView {
            running: status.fetcher.running,
            interval_seconds: status.fetcher.interval_seconds,
            instance_id: status.fetcher.instance_id,
            process_id: status.fetcher.process_id,
            controller: status.fetcher.controller,
            last_heartbeat_at: status.fetcher.last_heartbeat_at,
            expires_at: status.fetcher.expires_at,
        },
        sentiment_worker: WorkerView {
            running: status.sentiment_analyzer.running,
            interval_seconds: status.sentiment_analyzer.interval_seconds,
            instance_id: status.sentiment_analyzer.instance_id,
            process_id: status.sentiment_analyzer.process_id,
            controller: status.sentiment_analyzer.controller,
            last_heartbeat_at: status.sentiment_analyzer.last_heartbeat_at,
            expires_at: status.sentiment_analyzer.expires_at,
        },
        alert_worker: WorkerView {
            running: status.high_alert_checker.running,
            interval_seconds: status.high_alert_checker.interval_seconds,
            instance_id: status.high_alert_checker.instance_id,
            process_id: status.high_alert_checker.process_id,
            controller: status.high_alert_checker.controller,
            last_heartbeat_at: status.high_alert_checker.last_heartbeat_at,
            expires_at: status.high_alert_checker.expires_at,
        },
        agent_worker: WorkerView {
            running: status.agent.running,
            interval_seconds: status.agent.interval_seconds,
            instance_id: status.agent.instance_id,
            process_id: status.agent.process_id,
            controller: status.agent.controller,
            last_heartbeat_at: status.agent.last_heartbeat_at,
            expires_at: status.agent.expires_at,
        },
        sources: state
            .sources()
            .into_iter()
            .map(|source| {
                let article_count = source_counts.get(&source.id).copied().unwrap_or_default();
                let (source_status, last_error) = if status.fetcher.running {
                    ("polling".to_owned(), None)
                } else if let Some((status, error)) = source_events.get(&source.id) {
                    (status.clone(), error.clone())
                } else if article_count > 0 {
                    ("available".to_owned(), None)
                } else {
                    ("idle".to_owned(), None)
                };
                SourceView {
                    name: source.name,
                    endpoint: source.url.to_owned(),
                    status: source_status,
                    article_count,
                    collection_method: source.collection_method.to_owned(),
                    last_seen_at: status
                        .database
                        .by_source
                        .iter()
                        .find(|stats| stats.source == source.id)
                        .and_then(|stats| stats.last_seen_at.clone()),
                    last_error,
                }
            })
            .collect(),
        articles: page_data
            .items
            .into_iter()
            .map(|article| ArticleView {
                id: article.id,
                source: article.source,
                title: article.title,
                url: article.url,
                first_seen_at: article.first_seen_at,
                published_at: article.published_at,
                snippet: article.snippet,
                body_excerpt: article.body_excerpt,
                has_body: article.has_body,
                sentiment: article.ai_sentiment,
                summary: article.ai_summary,
                topics: article.ai_topics,
                alert_urgency: article.alert_urgency,
            })
            .collect(),
        deep_dives: deep_dives
            .into_iter()
            .map(|result| DeepDiveView {
                article_id: result.article_id,
                source: result.source,
                title: result.title,
                url: result.url,
                summary: result.summary,
                sentiment: result.sentiment,
                key_entities: result.key_entities,
                themes: result.themes,
                bias_assessment: result.bias_assessment,
                model: result.model,
                created_at: result.created_at,
            })
            .collect(),
        alerts: alerts
            .into_iter()
            .map(|alert| AlertView {
                source: alert.source,
                title: alert.title,
                url: alert.url,
                urgency: alert.alert_urgency.unwrap_or_default(),
                reason: alert.alert_reason.unwrap_or_default(),
                checked_at: alert.alert_checked_at.unwrap_or_default(),
            })
            .collect(),
        agent_runs: agent_runs
            .into_iter()
            .map(|run| AgentRunView {
                run_id: run.run_id,
                started_at: run.started_at,
                completed_at: run.completed_at,
                status: run.status,
                analyzed: run.analyzed,
                alerts_checked: run.alerts_checked,
                high_alerts: run.high_alerts,
                error: run.error,
            })
            .collect(),
        sentiments: analytics
            .sentiments
            .into_iter()
            .map(|count| NamedCountView {
                label: count.label,
                count: count.count,
            })
            .collect(),
        top_topics: analytics
            .top_topics
            .into_iter()
            .map(|topic| NamedCountView {
                label: topic.label,
                count: topic.count,
            })
            .collect(),
        hourly_by_source: analytics
            .hourly_by_source
            .into_iter()
            .map(|entry| HourlyCountView {
                hour: entry.hour,
                source: entry.source,
                count: entry.count,
            })
            .collect(),
        top_keywords: analytics
            .top_keywords
            .into_iter()
            .map(|keyword| NamedCountView {
                label: keyword.label,
                count: keyword.count,
            })
            .collect(),
        activity: activity
            .into_iter()
            .map(|event| ActivityView {
                at: event.at,
                level: event.level,
                message: event.message,
            })
            .collect(),
        search_query,
        source_filter: source_filter.map(|source| source.as_str().to_owned()),
        sort: sort.as_str().to_owned(),
        page,
        page_count,
        total_filtered: page_data.total,
        notice: (!status.ai_configured).then(|| {
            "AI provider is not configured; fetching and local reporting remain available."
                .to_owned()
        }),
    })
}

async fn execute(
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: std::result::Result<Json<Value>, JsonRejection>,
) -> Response {
    if let Err(response) = validate_origin(&headers) {
        return response;
    }
    let value = match payload {
        Ok(Json(value)) => value,
        Err(_) => {
            return ApiError::request_error("request body must be valid JSON").into_response();
        }
    };
    let command = match serde_json::from_value::<Command>(value) {
        Ok(command) => command,
        Err(_) => {
            return ApiError::request_error(
                "command does not match the declared IPP input contract",
            )
            .into_response();
        }
    };
    match executor::execute(&state, command).await {
        Ok(output) => (
            StatusCode::OK,
            Json(json!({
                "operation": output.operation,
                "status": "ok",
                "invocation_id": output.invocation_id,
                "data": output.result,
                "error": null
            })),
        )
            .into_response(),
        Err(failure) => ApiError::from(failure).into_response(),
    }
}

async fn fetch_once(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(data): Form<CommandData>,
) -> Response {
    run_form_command(
        &state,
        &headers,
        Command {
            operation: Operation::FetchOnce,
            data,
        },
    )
    .await
}

async fn start_fetch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(data): Form<CommandData>,
) -> Response {
    run_form_command(
        &state,
        &headers,
        Command {
            operation: Operation::FetchStart,
            data,
        },
    )
    .await
}

async fn stop_fetch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(data): Form<CommandData>,
) -> Response {
    run_form_command(
        &state,
        &headers,
        Command {
            operation: Operation::FetchStop,
            data,
        },
    )
    .await
}

async fn start_alerts(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(data): Form<CommandData>,
) -> Response {
    run_form_command(
        &state,
        &headers,
        Command {
            operation: Operation::AlertsStart,
            data,
        },
    )
    .await
}

async fn stop_alerts(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(data): Form<CommandData>,
) -> Response {
    run_form_command(
        &state,
        &headers,
        Command {
            operation: Operation::AlertsStop,
            data,
        },
    )
    .await
}

async fn analyze_pending(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(data): Form<CommandData>,
) -> Response {
    run_form_command(
        &state,
        &headers,
        Command {
            operation: Operation::SentimentAnalyze,
            data,
        },
    )
    .await
}

async fn start_sentiment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(data): Form<CommandData>,
) -> Response {
    run_form_command(
        &state,
        &headers,
        Command {
            operation: Operation::SentimentStart,
            data,
        },
    )
    .await
}

async fn stop_sentiment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(data): Form<CommandData>,
) -> Response {
    run_form_command(
        &state,
        &headers,
        Command {
            operation: Operation::SentimentStop,
            data,
        },
    )
    .await
}

async fn check_alerts(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(data): Form<CommandData>,
) -> Response {
    run_form_command(
        &state,
        &headers,
        Command {
            operation: Operation::AlertsCheck,
            data,
        },
    )
    .await
}

async fn run_agent_once(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(data): Form<CommandData>,
) -> Response {
    run_form_command(
        &state,
        &headers,
        Command {
            operation: Operation::AgentRunOnce,
            data,
        },
    )
    .await
}

async fn deep_dive_article(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(data): Form<CommandData>,
) -> Response {
    run_form_command(
        &state,
        &headers,
        Command {
            operation: Operation::DeepDiveRun,
            data,
        },
    )
    .await
}

async fn article_body(State(state): State<AppState>, Path(article_id): Path<i64>) -> Response {
    match state.database.article_body(article_id).await {
        Ok(Some(article)) => html_response(
            render_article_body_page(&ArticleBodyView {
                article_id: article.id,
                source: article.source,
                title: article.title,
                url: article.url,
                body: article.body,
            }),
            StatusCode::OK,
        ),
        Ok(None) => html_response(
            render_error_page("No captured article body is available for this record."),
            StatusCode::NOT_FOUND,
        ),
        Err(error) => {
            eprintln!("Could not load article body for record {article_id}: {error}");
            html_response(
                render_error_page("The captured article body could not be loaded."),
                StatusCode::INTERNAL_SERVER_ERROR,
            )
        }
    }
}

async fn start_agent(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(data): Form<CommandData>,
) -> Response {
    run_form_command(
        &state,
        &headers,
        Command {
            operation: Operation::AgentStart,
            data,
        },
    )
    .await
}

async fn stop_agent(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(data): Form<CommandData>,
) -> Response {
    run_form_command(
        &state,
        &headers,
        Command {
            operation: Operation::AgentStop,
            data,
        },
    )
    .await
}

async fn export_csv(State(state): State<AppState>, Query(query): Query<ExportQuery>) -> Response {
    let source = match query.source.as_deref().filter(|value| !value.is_empty()) {
        Some(source) => match NewsSource::from_id(source) {
            Some(source) => Some(source),
            None => {
                return ApiError::request_error("CSV source must be npr, bbc, or cnn")
                    .into_response();
            }
        },
        None => None,
    };
    let command = Command {
        operation: Operation::ArticlesExport,
        data: CommandData {
            limit: query.limit,
            offset: query.offset,
            source,
            ..CommandData::default()
        },
    };
    match executor::execute(&state, command).await {
        Ok(output) => {
            let Some(csv) = output.result.get("csv").and_then(serde_json::Value::as_str) else {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "CSV export operation returned an invalid result.",
                )
                    .into_response();
            };
            let mut response = Response::new(Body::from(csv.to_owned()));
            *response.status_mut() = StatusCode::OK;
            response.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/csv; charset=utf-8"),
            );
            response.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                HeaderValue::from_static("attachment; filename=\"iws-news-analysis.csv\""),
            );
            response.headers_mut().insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            if let Some(next_offset) = output.result.get("next_offset").and_then(Value::as_u64) {
                let limit = query.limit.unwrap_or(100);
                let mut next = format!("</api/v1/export/csv?limit={limit}&offset={next_offset}");
                if let Some(source) = source {
                    next.push_str("&source=");
                    next.push_str(source.as_str());
                }
                next.push_str(">; rel=\"next\"");
                match HeaderValue::from_str(&next) {
                    Ok(value) => {
                        response.headers_mut().insert(header::LINK, value);
                        response.headers_mut().insert(
                            header::HeaderName::from_static("x-next-offset"),
                            HeaderValue::from_str(&next_offset.to_string())
                                .expect("numeric next offset is a valid response header"),
                        );
                    }
                    Err(error) => {
                        eprintln!("Could not construct CSV pagination header: {error}");
                        return (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            "CSV pagination header could not be constructed.",
                        )
                            .into_response();
                    }
                }
            }
            response
        }
        Err(failure) => ApiError::from(failure).into_response(),
    }
}

async fn run_form_command(state: &AppState, headers: &HeaderMap, command: Command) -> Response {
    if let Err(response) = validate_origin(headers) {
        return response;
    }
    match executor::execute(state, command).await {
        Ok(_) => Redirect::to("/").into_response(),
        Err(failure) => ApiError::from(failure).into_response(),
    }
}

fn validate_origin(headers: &HeaderMap) -> std::result::Result<(), Response> {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return Ok(());
    };
    let origin = match origin
        .to_str()
        .ok()
        .and_then(|value| url::Url::parse(value).ok())
    {
        Some(origin) => origin,
        None => {
            return Err(ApiError::request_error_with_status(
                "Origin is invalid.",
                StatusCode::FORBIDDEN,
            )
            .into_response());
        }
    };
    let host = match headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| url::Url::parse(&format!("http://{value}")).ok())
    {
        Some(host) => host,
        None => {
            return Err(ApiError::request_error_with_status(
                "Host is invalid.",
                StatusCode::FORBIDDEN,
            )
            .into_response());
        }
    };

    if origin.scheme() == "http"
        && origin.host_str() == host.host_str()
        && origin.port_or_known_default() == host.port_or_known_default()
    {
        Ok(())
    } else {
        Err(ApiError::request_error_with_status(
            "Cross-origin actions are not allowed.",
            StatusCode::FORBIDDEN,
        )
        .into_response())
    }
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({"ok": true, "service": "iws-news-monitor"}))
}

async fn shutdown_signal() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        eprintln!("Could not install Ctrl+C shutdown handler: {error}");
    }
}

struct ApiError {
    status: StatusCode,
    code: &'static str,
    operation: String,
    invocation_id: String,
    message: String,
}

impl From<ExecutionFailure> for ApiError {
    fn from(failure: ExecutionFailure) -> Self {
        let (status, code) = match &failure.error {
            MonitorError::Validation(_) => (StatusCode::BAD_REQUEST, "invalid_request"),
            MonitorError::PollBusy
            | MonitorError::AnalysisBusy
            | MonitorError::AlertsBusy
            | MonitorError::AgentBusy
            | MonitorError::DeepDiveBusy
            | MonitorError::WorkerAlreadyRunning(_) => (StatusCode::CONFLICT, "operation_busy"),
            MonitorError::ArticleNotFound(_) => (StatusCode::NOT_FOUND, "article_not_found"),
            MonitorError::DeepDiveArticleUnavailable(_)
            | MonitorError::NoPendingDeepDiveArticle => {
                (StatusCode::UNPROCESSABLE_ENTITY, "deep_dive_unavailable")
            }
            MonitorError::AiNotConfigured => (StatusCode::SERVICE_UNAVAILABLE, "ai_not_configured"),
            MonitorError::AiBudgetExceeded(_) => {
                (StatusCode::TOO_MANY_REQUESTS, "ai_budget_exhausted")
            }
            MonitorError::Network(_)
            | MonitorError::HttpStatus(_)
            | MonitorError::ProviderStatus(_)
            | MonitorError::ProviderResponse(_)
            | MonitorError::Rss(_)
            | MonitorError::UnsafeArticleUrl(_)
            | MonitorError::TooManyRedirects
            | MonitorError::ResponseTooLarge => (StatusCode::BAD_GATEWAY, "upstream_error"),
            MonitorError::Database(_) | MonitorError::Io(_) | MonitorError::Task(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
            }
            MonitorError::Url(_) | MonitorError::Json(_) => {
                (StatusCode::BAD_REQUEST, "invalid_data")
            }
        };
        Self {
            status,
            code,
            operation: failure.operation,
            invocation_id: failure.invocation_id,
            message: failure.error.to_string(),
        }
    }
}

impl ApiError {
    fn request_error(message: &str) -> Self {
        Self::request_error_with_status(message, StatusCode::BAD_REQUEST)
    }

    fn request_error_with_status(message: &str, status: StatusCode) -> Self {
        Self {
            status,
            code: "invalid_request",
            operation: "invalid_request".to_owned(),
            invocation_id: Uuid::new_v4().to_string(),
            message: message.to_owned(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({
                "operation": self.operation,
                "status": "error",
                "invocation_id": self.invocation_id,
                "data": null,
                "error": {
                    "code": self.code,
                    "message": self.message
                }
            })),
        )
            .into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AppConfig, Database,
        config::build_http_client,
        models::{IncomingArticle, NewsSource},
    };
    use axum::body::to_bytes;

    #[test]
    fn mutating_requests_reject_cross_origin_browsers() {
        assert!(validate_origin(&HeaderMap::new()).is_ok());

        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, HeaderValue::from_static("127.0.0.1:8765"));
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:8765"),
        );
        assert!(validate_origin(&headers).is_ok());

        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://attacker.example"),
        );
        assert!(validate_origin(&headers).is_err());
    }

    #[test]
    fn command_export_and_alert_routes_are_declared_operations() {
        let export: Command = serde_json::from_value(json!({
            "operation": "articles.export",
            "data": {"limit": 100}
        }))
        .expect("valid export command");
        assert!(export.validate().is_ok());

        let alert: Command = serde_json::from_value(json!({"operation": "alerts.check"}))
            .expect("valid alert command");
        assert!(alert.validate().is_ok());

        let deep_dive: Command = serde_json::from_value(json!({
            "operation": "deep_dive.run",
            "data": {"article_id": 42}
        }))
        .expect("valid deep-dive command");
        assert!(deep_dive.validate().is_ok());
        let missing_article_id: Command = serde_json::from_value(json!({
            "operation": "deep_dive.run"
        }))
        .expect("deep-dive command parses before validation");
        assert!(missing_article_id.validate().is_ok());
    }

    #[tokio::test]
    async fn article_body_route_returns_bounded_escaped_html() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let database_path = directory.path().join("body-route.db");
        let database = Database::new(database_path.clone());
        database.initialize().await.expect("initialize");
        database
            .insert_articles(vec![IncomingArticle {
                source: NewsSource::Npr,
                title: "Body detail".to_owned(),
                url: "https://www.npr.org/body-detail".to_owned(),
                published_at: None,
                snippet: None,
            }])
            .await
            .expect("insert fixture");
        let article = database
            .list_articles(1, None)
            .await
            .expect("load article")
            .remove(0);
        database
            .save_body(
                article.id,
                format!("{}{}", "<script>alert(1)</script>", " word".repeat(900)),
            )
            .await
            .expect("save captured body");
        let state = AppState::new(
            AppConfig {
                database_path,
                bind_address: "127.0.0.1:0".parse().unwrap(),
                ai: None,
            },
            database,
            build_http_client().expect("build HTTP client"),
        );

        let response = article_body(State(state.clone()), Path(article.id)).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get("content-security-policy")
                .and_then(|value| value.to_str().ok()),
            Some(
                "default-src 'none'; img-src 'self'; style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'"
            )
        );
        let html = String::from_utf8(
            to_bytes(response.into_body(), 512 * 1024)
                .await
                .expect("read body response")
                .to_vec(),
        )
        .expect("body response is UTF-8");
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("Body detail"));
        assert!(html.contains("href=\"https://www.npr.org/body-detail\""));

        let missing = article_body(State(state), Path(i64::MAX)).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }
}
