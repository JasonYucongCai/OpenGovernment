use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default)]
pub struct DashboardCounts {
    pub total_articles: u64,
    pub articles_with_body: u64,
    pub analyzed_articles: u64,
    pub pending_analysis: u64,
    pub pending_alerts: u64,
    pub high_alerts: u64,
    pub ai_calls_today: u64,
    pub agent_runs_today: u64,
}

#[derive(Debug, Clone, Default)]
pub struct WorkerView {
    pub running: bool,
    pub interval_seconds: Option<u64>,
    pub instance_id: Option<String>,
    pub process_id: Option<u32>,
    pub controller: Option<String>,
    pub last_heartbeat_at: Option<String>,
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SourceView {
    pub name: String,
    pub endpoint: String,
    pub collection_method: String,
    pub status: String,
    pub article_count: u64,
    pub last_seen_at: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ArticleView {
    pub id: i64,
    pub source: String,
    pub title: String,
    pub url: String,
    pub first_seen_at: String,
    pub published_at: Option<String>,
    pub snippet: Option<String>,
    pub body_excerpt: Option<String>,
    pub has_body: bool,
    pub sentiment: Option<String>,
    pub summary: Option<String>,
    pub topics: Option<String>,
    pub alert_urgency: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct ArticleBodyView {
    pub article_id: i64,
    pub source: String,
    pub title: String,
    pub url: String,
    pub body: String,
}

#[derive(Debug, Clone, Default)]
pub struct AlertView {
    pub source: String,
    pub title: String,
    pub url: String,
    pub urgency: i64,
    pub reason: String,
    pub checked_at: String,
}

#[derive(Debug, Clone, Default)]
pub struct NamedCountView {
    pub label: String,
    pub count: u64,
}

#[derive(Debug, Clone, Default)]
pub struct HourlyCountView {
    pub hour: String,
    pub source: String,
    pub count: u64,
}

#[derive(Debug, Clone, Default)]
pub struct DeepDiveView {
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

#[derive(Debug, Clone, Default)]
pub struct AgentRunView {
    pub run_id: String,
    pub started_at: String,
    pub completed_at: Option<String>,
    pub status: String,
    pub analyzed: u64,
    pub alerts_checked: u64,
    pub high_alerts: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ActivityView {
    pub at: String,
    pub level: String,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct DashboardSnapshot {
    pub generated_at: String,
    pub node_id: String,
    pub service_state: String,
    pub database_path: String,
    pub ai_configured: bool,
    pub ai_model: Option<String>,
    pub ai_max_calls_per_day: Option<u32>,
    pub counts: DashboardCounts,
    pub fetcher: WorkerView,
    pub sentiment_worker: WorkerView,
    pub alert_worker: WorkerView,
    pub agent_worker: WorkerView,
    pub sources: Vec<SourceView>,
    pub articles: Vec<ArticleView>,
    pub alerts: Vec<AlertView>,
    pub sentiments: Vec<NamedCountView>,
    pub top_topics: Vec<NamedCountView>,
    pub hourly_by_source: Vec<HourlyCountView>,
    pub top_keywords: Vec<NamedCountView>,
    pub deep_dives: Vec<DeepDiveView>,
    pub agent_runs: Vec<AgentRunView>,
    pub activity: Vec<ActivityView>,
    pub search_query: String,
    pub source_filter: Option<String>,
    pub sort: String,
    pub page: u32,
    pub page_count: u32,
    pub total_filtered: u64,
    pub notice: Option<String>,
}

const STYLES: &str = r#"
:root {
  color-scheme: light;
  --paper: #f4f7f4;
  --surface: #fbfcfa;
  --surface-strong: #ffffff;
  --surface-muted: #edf2ed;
  --ink: #202d29;
  --ink-soft: #41534a;
  --muted: #74807b;
  --line: #e1e8e2;
  --green: #176657;
  --green-deep: #124f44;
  --green-soft: #e0f2e7;
  --acid: #d8ff77;
  --amber: #8a5a16;
  --amber-soft: #fff3dc;
  --coral: #a63d37;
  --coral-soft: #fff0ee;
  --shadow: 0 12px 32px rgb(32 55 46 / 7%);
  font-family: "IBM Plex Sans", "Segoe UI", sans-serif;
}
* { box-sizing: border-box; }
body { margin: 0; min-width: 320px; background: var(--paper); color: var(--ink); }
button, input, select { font: inherit; }
a { color: var(--green-deep); text-underline-offset: 3px; }
a:hover { color: var(--green); }
.app-shell { display: grid; grid-template-columns: 248px minmax(0, 1fr); min-height: 100vh; }
.sidebar { position: sticky; top: 0; display: flex; flex-direction: column; height: 100vh; padding: 22px 15px 16px; background: #eaf0ea; border-right: 1px solid #dce5dc; }
.brand { display: flex; align-items: center; gap: 11px; padding: 3px 4px 20px; border-bottom: 1px solid #dce5dc; }
.brand-mark { display: grid; place-items: center; width: 40px; height: 40px; border-radius: 12px; background: var(--green); color: #fff; font: 700 12px "IBM Plex Mono", Consolas, monospace; }
.brand-copy { display: grid; gap: 2px; font-size: 12px; }
.brand-copy strong { font-size: 13px; font-weight: 650; }
.brand-copy span { color: var(--muted); font-size: 11px; }
.side-label, .eyebrow, .label { color: var(--muted); font: 600 10px "IBM Plex Mono", Consolas, monospace; letter-spacing: .08em; text-transform: uppercase; }
.side-label { margin: 24px 8px 8px; }
.nav-list { display: grid; gap: 4px; }
.nav-list a { display: flex; align-items: center; gap: 10px; min-height: 38px; padding: 8px 10px; border-radius: 7px; color: #56665e; text-decoration: none; font-size: 12px; }
.nav-list a:hover, .nav-list a.active { color: var(--green-deep); background: #dce9dd; }
.nav-icon { display: grid; place-items: center; width: 22px; color: var(--green); font: 600 11px "IBM Plex Mono", Consolas, monospace; }
.sidebar-card { margin-top: auto; padding: 13px; border: 1px solid #d6e1d7; border-radius: 10px; background: rgb(255 255 255 / 72%); }
.sidebar-card strong { display: block; margin-top: 6px; font-size: 12px; }
.sidebar-card p { margin: 5px 0 0; color: var(--muted); font-size: 11px; line-height: 1.5; }
.sidebar-foot { margin-top: 12px; color: #8c9890; font: 9px "IBM Plex Mono", Consolas, monospace; }
.workspace { min-width: 0; padding: 0 clamp(16px, 3vw, 42px) 40px; }
.topbar { display: flex; align-items: center; justify-content: space-between; min-height: 62px; border-bottom: 1px solid var(--line); }
.breadcrumbs { display: flex; align-items: center; gap: 8px; color: #8a958e; font-size: 11px; }
.breadcrumbs strong { color: var(--ink-soft); font-weight: 600; }
.topbar-right { display: flex; align-items: center; gap: 12px; }
.pill { display: inline-flex; align-items: center; gap: 7px; padding: 7px 10px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface-strong); color: var(--ink-soft); font-size: 10px; }
.pill-dot { width: 7px; height: 7px; border-radius: 50%; background: #40a879; box-shadow: 0 0 0 3px rgb(64 168 121 / 12%); }
.page-intro { display: flex; justify-content: space-between; align-items: flex-end; gap: 20px; padding: 26px 0 20px; }
.page-intro h1 { margin: 5px 0 0; font-size: clamp(24px, 3vw, 33px); font-weight: 650; letter-spacing: -.04em; }
.page-intro p { margin: 7px 0 0; color: var(--muted); font-size: 12px; line-height: 1.55; }
.intro-meta { display: grid; justify-items: end; gap: 7px; color: var(--muted); font: 10px "IBM Plex Mono", Consolas, monospace; text-align: right; }
.notice { margin: 0 0 16px; padding: 11px 13px; border: 1px solid #f0c6bb; border-radius: 8px; background: var(--coral-soft); color: #874239; font-size: 12px; }
.metrics { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 10px; }
.metric { min-width: 0; padding: 14px 15px; border: 1px solid var(--line); border-radius: 10px; background: var(--surface-strong); box-shadow: 0 4px 12px rgb(32 55 46 / 3%); }
.metric-value { margin-top: 8px; color: var(--ink); font-size: clamp(20px, 2.2vw, 27px); font-weight: 650; letter-spacing: -.04em; overflow-wrap: anywhere; }
.metric-note { margin-top: 4px; color: var(--muted); font-size: 10px; line-height: 1.4; }
.section-heading { display: flex; align-items: flex-end; justify-content: space-between; gap: 12px; margin: 25px 0 11px; }
.section-heading h2 { margin: 3px 0 0; font-size: 15px; font-weight: 650; }
.section-heading p { margin: 5px 0 0; color: var(--muted); font-size: 11px; }
.worker-grid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 11px; }
.worker-card, .panel, .source-card { min-width: 0; border: 1px solid var(--line); border-radius: 11px; background: var(--surface-strong); box-shadow: 0 4px 14px rgb(32 55 46 / 3%); }
.worker-card { padding: 13px; }
.worker-top { display: flex; justify-content: space-between; gap: 8px; align-items: flex-start; }
.worker-card h3 { margin: 0; font-size: 12px; font-weight: 650; }
.worker-card p { min-height: 31px; margin: 7px 0 11px; color: var(--muted); font-size: 10px; line-height: 1.5; }
.worker-status { display: inline-flex; align-items: center; gap: 5px; padding: 4px 7px; border-radius: 999px; background: var(--surface-muted); color: var(--muted); font: 9px "IBM Plex Mono", Consolas, monospace; white-space: nowrap; }
.worker-status.running { background: var(--green-soft); color: var(--green-deep); }
.worker-status .pill-dot { width: 6px; height: 6px; box-shadow: none; background: #9ba79f; }
.worker-status.running .pill-dot { background: #40a879; }
.worker-controls { display: flex; flex-wrap: wrap; align-items: end; gap: 7px; }
.worker-controls form { display: flex; flex-wrap: wrap; align-items: end; gap: 6px; margin: 0; }
.field { display: grid; gap: 4px; color: var(--muted); font: 9px "IBM Plex Mono", Consolas, monospace; }
.field input { width: 62px; padding: 6px 7px; border: 1px solid var(--line); border-radius: 6px; background: #fff; color: var(--ink); font: 11px "IBM Plex Mono", Consolas, monospace; }
.button { display: inline-flex; align-items: center; justify-content: center; min-height: 30px; padding: 6px 9px; border: 1px solid var(--green); border-radius: 6px; background: var(--green); color: #fff; cursor: pointer; font-size: 10px; font-weight: 600; text-decoration: none; }
.button:hover { background: var(--green-deep); color: #fff; }
.button.secondary { background: #fff; color: var(--green); }
.button.secondary:hover { background: var(--green-soft); }
.button.compact { padding-inline: 8px; }
.source-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px; }
.source-card { padding: 13px 14px; }
.source-card-head { display: flex; justify-content: space-between; gap: 8px; align-items: center; }
.source-card h3 { margin: 0; font-size: 12px; }
.source-card p { margin: 7px 0; color: var(--muted); font-size: 10px; overflow-wrap: anywhere; }
.source-meta { display: flex; justify-content: space-between; gap: 8px; color: var(--muted); font: 9px "IBM Plex Mono", Consolas, monospace; }
.badge { display: inline-block; padding: 4px 7px; border-radius: 999px; background: var(--green-soft); color: var(--green-deep); font: 9px "IBM Plex Mono", Consolas, monospace; white-space: nowrap; }
.badge.warn { background: var(--amber-soft); color: var(--amber); }
.badge.alert { background: var(--coral-soft); color: var(--coral); }
.main-grid { display: grid; grid-template-columns: minmax(0, 1.65fr) minmax(310px, .85fr); gap: 14px; align-items: start; margin-top: 20px; }
.column { display: grid; gap: 14px; min-width: 0; }
.panel { overflow: hidden; }
.panel-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; min-height: 50px; padding: 12px 15px; border-bottom: 1px solid var(--line); }
.panel-head h2 { margin: 0; font-size: 13px; font-weight: 650; }
.panel-subtitle { margin-top: 4px; color: var(--muted); font-size: 10px; }
.panel-body { padding: 13px 15px; }
.filter-bar { display: flex; flex-wrap: wrap; align-items: end; gap: 8px; padding: 12px 15px; border-bottom: 1px solid var(--line); background: #f8faf8; }
.filter-bar label { display: grid; gap: 4px; color: var(--muted); font: 9px "IBM Plex Mono", Consolas, monospace; }
.filter-bar input, .filter-bar select { min-height: 31px; padding: 6px 8px; border: 1px solid var(--line); border-radius: 6px; background: #fff; color: var(--ink); font: 11px "IBM Plex Sans", "Segoe UI", sans-serif; }
.filter-bar input { width: min(230px, 45vw); }
.table-wrap { overflow-x: auto; }
table { width: 100%; border-collapse: collapse; text-align: left; }
th { padding: 9px 10px; background: #f2f6f2; color: var(--muted); font: 600 9px "IBM Plex Mono", Consolas, monospace; letter-spacing: .06em; text-transform: uppercase; white-space: nowrap; }
td { padding: 10px; border-top: 1px solid #edf1ed; vertical-align: top; font-size: 11px; }
.headline-cell { min-width: 220px; max-width: 560px; font-weight: 600; }
.headline-cell a { text-decoration: none; }
.headline-cell a:hover { text-decoration: underline; }
.subtext { display: block; margin-top: 4px; color: var(--muted); font-size: 10px; font-weight: 400; line-height: 1.45; overflow-wrap: anywhere; }
.article-body { max-height: 78vh; overflow: auto; margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; color: var(--ink-soft); font: 12px/1.7 "IBM Plex Sans", system-ui, sans-serif; }
details.context { margin-top: 5px; color: var(--muted); font-size: 10px; font-weight: 400; }
details.context summary { cursor: pointer; color: var(--green); }
details.context p { max-width: 580px; margin: 5px 0; font-weight: 400; line-height: 1.5; white-space: pre-wrap; overflow-wrap: anywhere; }
.pagination { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 11px 15px; border-top: 1px solid var(--line); color: var(--muted); font: 10px "IBM Plex Mono", Consolas, monospace; }
.pagination a { text-decoration: none; }
.chart-grid { display: grid; grid-template-columns: minmax(0, 1.1fr) minmax(0, .9fr); gap: 10px; }
.chart-card { min-width: 0; padding: 10px; border: 1px solid var(--line); border-radius: 8px; background: #fff; }
.chart-card h3 { margin: 1px 3px 7px; color: var(--ink-soft); font-size: 10px; font-weight: 650; }
.chart-card img { display: block; width: 100%; height: auto; min-height: 130px; }
.source-list, .alert-list, .activity-list, .run-list, .deep-dive-list { display: grid; gap: 8px; }
.alert-row, .activity-row, .run-row { padding: 10px; border: 1px solid var(--line); border-radius: 8px; background: #fff; }
.alert-row { border-left: 3px solid var(--coral); }
.deep-dive { padding: 10px; border: 1px solid var(--line); border-radius: 8px; background: #fff; }
.deep-dive summary { cursor: pointer; color: var(--ink); font-size: 11px; font-weight: 600; line-height: 1.5; }
.deep-dive summary .subtext { font-weight: 400; }
.deep-dive-content { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; padding-top: 12px; }
.deep-dive-field { min-width: 0; padding: 9px; border-radius: 7px; background: #f5f8f5; }
.deep-dive-field p { margin: 6px 0 0; color: var(--ink-soft); font-size: 10px; line-height: 1.55; overflow-wrap: anywhere; }
.deep-dive-field ul { margin: 6px 0 0; padding-left: 16px; color: var(--ink-soft); font-size: 10px; line-height: 1.6; overflow-wrap: anywhere; }
.alert-row strong { display: block; font-size: 11px; line-height: 1.45; }
.alert-row small, .activity-row small, .run-row small { display: block; margin-top: 4px; color: var(--muted); font-size: 9px; line-height: 1.45; overflow-wrap: anywhere; }
.activity-row { display: grid; grid-template-columns: 55px minmax(0,1fr); gap: 8px; }
.activity-level { color: var(--green); font: 600 9px "IBM Plex Mono", Consolas, monospace; text-transform: uppercase; }
.activity-level.error, .activity-level.alert { color: var(--coral); }
.activity-level.warn { color: var(--amber); }
.run-row { display: grid; grid-template-columns: 1fr auto; gap: 7px; }
.run-row strong { font-size: 10px; }
.run-counts { color: var(--green-deep); font: 9px "IBM Plex Mono", Consolas, monospace; text-align: right; }
.summary-list { display: grid; gap: 6px; margin-top: 8px; }
.summary-row { display: flex; justify-content: space-between; gap: 10px; padding: 7px 8px; border-radius: 6px; background: #f2f6f2; font-size: 10px; }
.summary-row span:last-child { color: var(--green); font: 600 10px "IBM Plex Mono", Consolas, monospace; }
.layers { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 7px; }
.layer { min-width: 0; padding: 8px; border: 1px solid var(--line); border-radius: 7px; background: #fff; }
.layer b { display: block; margin-bottom: 4px; color: var(--green); font: 600 9px "IBM Plex Mono", Consolas, monospace; }
.layer span { display: block; color: var(--muted); font-size: 9px; line-height: 1.35; }
.empty { padding: 12px 2px; color: var(--muted); font-size: 11px; line-height: 1.5; }
.footer { display: flex; justify-content: space-between; flex-wrap: wrap; gap: 8px; margin-top: 17px; color: var(--muted); font: 9px "IBM Plex Mono", Consolas, monospace; }
@media (max-width: 1180px) { .metrics { grid-template-columns: repeat(3,minmax(0,1fr)); } .worker-grid { grid-template-columns: repeat(2,minmax(0,1fr)); } .main-grid { grid-template-columns: 1fr; } }
@media (max-width: 760px) { .app-shell { grid-template-columns: 1fr; } .sidebar { position: static; height: auto; padding: 12px 16px; } .brand { padding-bottom: 10px; } .side-label, .nav-list, .sidebar-card, .sidebar-foot { display: none; } .workspace { padding-inline: 13px; } .topbar { min-height: 47px; } .metrics { grid-template-columns: repeat(2,minmax(0,1fr)); } .source-grid { grid-template-columns: 1fr; } .chart-grid { grid-template-columns: 1fr; } .deep-dive-content { grid-template-columns: 1fr; } .layers { grid-template-columns: repeat(2,minmax(0,1fr)); } .page-intro { align-items: flex-start; flex-direction: column; } .intro-meta { justify-items: start; text-align: left; } }
@media (max-width: 460px) { .worker-grid { grid-template-columns: 1fr; } .filter-bar input { width: 100%; } .filter-bar label:first-child { flex: 1 1 100%; } .breadcrumbs { font-size: 9px; } .topbar-right .pill:nth-child(2) { display: none; } }
"#;

pub fn render_dashboard(snapshot: &DashboardSnapshot) -> String {
    let mut html = String::new();
    html.push_str("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">");
    html.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">");
    html.push_str("<meta http-equiv=\"refresh\" content=\"20\">");
    html.push_str("<title>IWS News Monitor</title><style>");
    html.push_str(STYLES);
    html.push_str("</style></head><body><div class=\"app-shell\">");
    render_sidebar(&mut html, snapshot);

    html.push_str("<main class=\"workspace\">");
    html.push_str("<header class=\"topbar\"><div class=\"breadcrumbs\">");
    html.push_str("<span>Information Welfare System</span><span>›</span>");
    html.push_str("<span>Arsenal</span><span>›</span><strong>News Monitor</strong></div>");
    html.push_str(
        "<div class=\"topbar-right\"><span class=\"pill\"><span class=\"pill-dot\"></span>",
    );
    html.push_str(&escape_html(&snapshot.service_state));
    html.push_str("</span><span class=\"pill\">IPP 0.3.0</span></div></header>");

    html.push_str("<section class=\"page-intro\"><div><div class=\"eyebrow\">Independent news intelligence</div>");
    html.push_str("<h1>News monitor</h1><p>Collect, enrich, and triage public reporting with a bounded IWS process.</p>");
    html.push_str("</div><div class=\"intro-meta\"><span>NODE · ");
    html.push_str(&escape_html(&snapshot.node_id));
    html.push_str("</span><span>REFRESHED · ");
    html.push_str(&escape_html(&snapshot.generated_at));
    html.push_str("</span><span>DATABASE · ");
    html.push_str(&escape_html(&snapshot.database_path));
    html.push_str("</span><span>AI PROVIDER · ");
    if snapshot.ai_configured {
        html.push_str(&escape_html(
            snapshot.ai_model.as_deref().unwrap_or("configured"),
        ));
    } else {
        html.push_str("NOT CONFIGURED");
    }
    html.push_str("</span></div></section>");

    if let Some(notice) = snapshot.notice.as_deref().filter(|value| !value.is_empty()) {
        html.push_str("<div class=\"notice\" role=\"alert\">");
        html.push_str(&escape_html(notice));
        html.push_str("</div>");
    }

    render_metrics(&mut html, snapshot);
    html.push_str("<div class=\"section-heading\"><div><div class=\"eyebrow\">Control plane</div>");
    html.push_str("<h2>Independent workers</h2><p>SQLite heartbeats show CLI and dashboard-managed workers across processes. These form controls start/stop only workers managed by this dashboard; stop independent CLI workers with Ctrl+C in their terminal.</p>");
    html.push_str("</div><span class=\"badge\">LOCAL-FIRST · LOOPBACK</span></div>");
    render_workers(&mut html, snapshot);
    html.push_str("<div id=\"sources\" class=\"section-heading\"><div><div class=\"eyebrow\">L10 · source capability</div>");
    html.push_str("<h2>Publisher health</h2><p>Fixed HTTPS publishers; source errors are isolated per cycle.</p></div></div>");
    render_sources(&mut html, snapshot);
    render_content(&mut html, snapshot);
    render_ipp_layers(&mut html);
    html.push_str("<footer class=\"footer\"><span>F → Γ → Ω + Ξ · local-first · summary activity, no hash-chain claim</span>");
    html.push_str("<span>AI budget · ");
    if snapshot.ai_configured {
        html.push_str(&snapshot.counts.ai_calls_today.to_string());
        html.push_str(" / ");
        html.push_str(
            &snapshot
                .ai_max_calls_per_day
                .unwrap_or_default()
                .to_string(),
        );
        html.push_str(" calls today");
    } else {
        html.push_str("provider not configured");
    }
    html.push_str("</span></footer></main></div></body></html>");
    html
}

pub fn render_error_page(message: &str) -> String {
    let mut html = String::new();
    html.push_str("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">");
    html.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">");
    html.push_str("<title>IWS News Monitor · unavailable</title><style>");
    html.push_str(STYLES);
    html.push_str("</style></head><body><main class=\"workspace\" style=\"max-width:900px;margin:10vh auto\">");
    html.push_str(
        "<div class=\"panel\"><div class=\"panel-head\"><h2>News Monitor is unavailable</h2>",
    );
    html.push_str(
        "<span class=\"badge alert\">SERVICE ERROR</span></div><div class=\"panel-body\">",
    );
    html.push_str("<p class=\"empty\">");
    html.push_str(&escape_html(message));
    html.push_str("</p><a class=\"button secondary\" href=\"/\">Retry dashboard</a></div></div></main></body></html>");
    html
}

pub fn render_article_body_page(article: &ArticleBodyView) -> String {
    let mut html = String::new();
    html.push_str("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">");
    html.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">");
    html.push_str("<title>IWS News Monitor · captured article body</title><style>");
    html.push_str(STYLES);
    html.push_str("</style></head><body><main class=\"workspace\" style=\"max-width:1000px;margin:32px auto\">");
    html.push_str("<a class=\"button secondary\" href=\"/\">← Back to news monitor</a><section class=\"panel\" style=\"margin-top:14px\"><div class=\"panel-head\"><div>");
    html.push_str("<h1>");
    html.push_str(&escape_html(&article.title));
    html.push_str("</h1><div class=\"panel-subtitle\">");
    html.push_str(&escape_html(&article.source.to_uppercase()));
    html.push_str(" · Article record #");
    html.push_str(&article.article_id.to_string());
    html.push_str(" · bounded at 40,000 characters · untrusted source text</div>");
    if let Some(url) = safe_publisher_url(&article.source, &article.url) {
        html.push_str("<a class=\"subtext\" href=\"");
        html.push_str(&escape_html(url));
        html.push_str("\" target=\"_blank\" rel=\"noopener noreferrer\">Open original report</a>");
    }
    html.push_str("</div></div><div class=\"panel-body\"><pre class=\"article-body\">");
    html.push_str(&escape_html(&article.body));
    html.push_str("</pre></div></section></main></body></html>");
    html
}

fn render_sidebar(html: &mut String, snapshot: &DashboardSnapshot) {
    html.push_str(
        "<aside class=\"sidebar\"><div class=\"brand\"><div class=\"brand-mark\">IWS</div>",
    );
    html.push_str("<div class=\"brand-copy\"><strong>Information Welfare</strong><span>System · Arsenal</span></div></div>");
    html.push_str("<div class=\"side-label\">Workspace</div><nav class=\"nav-list\" aria-label=\"Dashboard navigation\">");
    for (href, icon, label) in [
        ("#overview", "OV", "Overview"),
        ("#workers", "WK", "Workers"),
        ("#sources", "SRC", "Sources"),
        ("#news", "NW", "News feed"),
        ("#analytics", "AN", "Analytics"),
        ("#alerts", "AL", "Alert triage"),
        ("#deep-dives", "DD", "Deep dives"),
        ("#agent-runs", "AG", "Agent runs"),
    ] {
        html.push_str("<a href=\"");
        html.push_str(href);
        html.push_str("\"><span class=\"nav-icon\">");
        html.push_str(icon);
        html.push_str("</span>");
        html.push_str(label);
        html.push_str("</a>");
    }
    html.push_str("</nav><div class=\"sidebar-card\"><div class=\"label\">IPP node</div><strong>");
    html.push_str(&escape_html(&snapshot.node_id));
    html.push_str(
        "</strong><p>Declaration F · Object Ω · Executor Ξ<br>External edge minima: zero.</p>",
    );
    html.push_str("<div class=\"label\">Provider budget</div><p>");
    if snapshot.ai_configured {
        html.push_str("Daily requests · ");
        html.push_str(&snapshot.counts.ai_calls_today.to_string());
        html.push_str(" / ");
        html.push_str(
            &snapshot
                .ai_max_calls_per_day
                .unwrap_or_default()
                .to_string(),
        );
    } else {
        html.push_str("AI disabled until a provider key is configured.");
    }
    html.push_str("</p></div>");
    html.push_str("<div class=\"sidebar-foot\">NEWS ARSENAL · v0.1 · WINDOWS / RUST</div></aside>");
}

fn render_metrics(html: &mut String, snapshot: &DashboardSnapshot) {
    html.push_str("<section id=\"overview\" class=\"metrics\" aria-label=\"Key metrics\">");
    for (label, value, note) in [
        (
            "Articles",
            snapshot.counts.total_articles,
            "deduplicated by URL",
        ),
        (
            "Body coverage",
            snapshot.counts.articles_with_body,
            "article text extracted",
        ),
        (
            "Analysis queue",
            snapshot.counts.pending_analysis,
            "awaiting sentiment",
        ),
        (
            "Alert queue",
            snapshot.counts.pending_alerts,
            "awaiting urgency triage",
        ),
        (
            "High urgency",
            snapshot.counts.high_alerts,
            "score 7 or higher",
        ),
        (
            "AI requests",
            snapshot.counts.ai_calls_today,
            "provider calls today (UTC)",
        ),
    ] {
        html.push_str("<article class=\"metric\"><div class=\"label\">");
        html.push_str(label);
        html.push_str("</div><div class=\"metric-value\">");
        html.push_str(&value.to_string());
        html.push_str("</div><div class=\"metric-note\">");
        html.push_str(note);
        html.push_str("</div></article>");
    }
    html.push_str("</section>");
}

struct ControlField<'a> {
    name: &'a str,
    label: &'a str,
    value: u64,
    minimum: u64,
    maximum: u64,
}

fn worker_card(
    html: &mut String,
    title: &str,
    description: &str,
    worker: &WorkerView,
    start_action: &str,
    stop_action: &str,
    once_action: Option<(&str, &str)>,
    fields: &[ControlField<'_>],
) {
    html.push_str("<article class=\"worker-card\"><div class=\"worker-top\"><h3>");
    html.push_str(&escape_html(title));
    html.push_str("</h3><span class=\"worker-status");
    if worker.running {
        html.push_str(" running");
    }
    html.push_str("\"><span class=\"pill-dot\"></span>");
    if worker.running {
        html.push_str("RUNNING");
        if let Some(interval) = worker.interval_seconds {
            html.push_str(" · ");
            html.push_str(&interval.to_string());
            html.push('s');
        }
        if let Some(controller) = worker.controller.as_deref() {
            html.push_str(" · ");
            html.push_str(&escape_html(controller));
        }
    } else {
        html.push_str("STOPPED");
    }
    html.push_str("</span></div><p>");
    html.push_str(&escape_html(description));
    html.push_str("</p><div class=\"subtext worker-origin\">");
    match (worker.running, worker.controller.as_deref()) {
        (true, Some("cli")) => {
            html.push_str("Independent CLI process. Stop it with Ctrl+C in its terminal; dashboard stop actions cannot control it.");
        }
        (true, Some("server")) => {
            html.push_str("Managed by this dashboard process. Use the dashboard stop action.");
        }
        (true, _) => {
            html.push_str(
                "An active worker heartbeat is visible; process control is not identified.",
            );
        }
        (false, _) => {
            html.push_str("No active worker heartbeat. Controls below manage workers in this dashboard process only.");
        }
    }
    if let Some(process_id) = worker.process_id {
        html.push_str(" PID ");
        html.push_str(&process_id.to_string());
        html.push('.');
    }
    if let Some(instance_id) = worker.instance_id.as_deref() {
        html.push_str(" Instance ");
        html.push_str(&escape_html(instance_id));
        html.push('.');
    }
    if let Some(last_heartbeat_at) = worker.last_heartbeat_at.as_deref() {
        html.push_str(" Last heartbeat: ");
        html.push_str(&escape_html(last_heartbeat_at));
        html.push('.');
    }
    if let Some(expires_at) = worker.expires_at.as_deref() {
        html.push_str(" Lease expires: ");
        html.push_str(&escape_html(expires_at));
        html.push('.');
    }
    html.push_str("</div><div class=\"worker-controls\">");
    let external_cli_active = worker.running && worker.controller.as_deref() == Some("cli");
    if external_cli_active {
        html.push_str(
            "<button class=\"button\" type=\"button\" disabled>CLI worker active</button>",
        );
    } else {
        html.push_str("<form method=\"post\" action=\"");
        html.push_str(start_action);
        html.push_str("\">");
        for field in fields {
            html.push_str("<label class=\"field\">");
            html.push_str(&escape_html(field.label));
            html.push_str("<input type=\"number\" name=\"");
            html.push_str(field.name);
            html.push_str("\" min=\"");
            html.push_str(&field.minimum.to_string());
            html.push_str("\" max=\"");
            html.push_str(&field.maximum.to_string());
            html.push_str("\" value=\"");
            html.push_str(&field.value.to_string());
            html.push_str("\" required></label>");
        }
        html.push_str(
            "<button class=\"button\" type=\"submit\">Start server-managed</button></form>",
        );
    }
    if worker.running && worker.controller.as_deref() == Some("server") {
        html.push_str("<form method=\"post\" action=\"");
        html.push_str(stop_action);
        html.push_str("\"><button class=\"button secondary\" type=\"submit\">Stop server-managed</button></form>");
    } else {
        html.push_str("<button class=\"button secondary\" type=\"button\" disabled>Stop server-managed</button>");
    }
    if let Some((action, label)) = once_action {
        html.push_str("<form method=\"post\" action=\"");
        html.push_str(action);
        html.push_str("\"><button class=\"button secondary\" type=\"submit\">");
        html.push_str(&escape_html(label));
        html.push_str("</button></form>");
    }
    html.push_str("</div></article>");
}

fn render_workers(html: &mut String, snapshot: &DashboardSnapshot) {
    html.push_str("<section id=\"workers\" class=\"worker-grid\" aria-label=\"Worker controls\">");
    worker_card(
        html,
        "Feed collector",
        "NPR, BBC RSS, and CNN Lite · bounded body enrichment",
        &snapshot.fetcher,
        "/api/v1/fetch/start",
        "/api/v1/fetch/stop",
        Some(("/api/v1/fetch/once", "Fetch once")),
        &[ControlField {
            name: "interval_seconds",
            label: "Seconds",
            value: 30,
            minimum: 5,
            maximum: 86_400,
        }],
    );
    worker_card(
        html,
        "Integrated news agent",
        "Detects pending records, summarizes sentiment, and triages urgency",
        &snapshot.agent_worker,
        "/api/v1/agent/start",
        "/api/v1/agent/stop",
        Some(("/api/v1/agent/run", "Run cycle")),
        &[
            ControlField {
                name: "interval_seconds",
                label: "Seconds",
                value: 30,
                minimum: 5,
                maximum: 86_400,
            },
            ControlField {
                name: "limit",
                label: "Analysis batch",
                value: 5,
                minimum: 1,
                maximum: 50,
            },
            ControlField {
                name: "alert_batch",
                label: "Alert batch",
                value: 3,
                minimum: 1,
                maximum: 10,
            },
        ],
    );
    worker_card(
        html,
        "Sentiment worker",
        "Independent optional continuous summaries, sentiment, and topics",
        &snapshot.sentiment_worker,
        "/api/v1/sentiment/start",
        "/api/v1/sentiment/stop",
        None,
        &[
            ControlField {
                name: "interval_seconds",
                label: "Seconds",
                value: 30,
                minimum: 5,
                maximum: 86_400,
            },
            ControlField {
                name: "limit",
                label: "Batch",
                value: 5,
                minimum: 1,
                maximum: 50,
            },
        ],
    );
    worker_card(
        html,
        "Alert-only worker",
        "Independent urgency-only checks · default threshold 7/10",
        &snapshot.alert_worker,
        "/api/v1/alerts/start",
        "/api/v1/alerts/stop",
        Some(("/api/v1/alerts/check", "Check now")),
        &[
            ControlField {
                name: "interval_seconds",
                label: "Seconds",
                value: 10,
                minimum: 3,
                maximum: 86_400,
            },
            ControlField {
                name: "alert_batch",
                label: "Batch",
                value: 3,
                minimum: 1,
                maximum: 10,
            },
        ],
    );
    html.push_str("</section><section class=\"panel\" style=\"margin-top:11px\"><div class=\"panel-head\"><div>");
    html.push_str("<h2>Manual analysis</h2><div class=\"panel-subtitle\">Select a bounded batch, publisher, and whether article bodies should be sent to the configured provider.</div>");
    html.push_str("</div><span class=\"badge warn\">AI · OPTIONAL</span></div>");
    html.push_str("<form class=\"filter-bar\" method=\"post\" action=\"/api/v1/analysis/run\"><label>Batch size");
    html.push_str(
        "<input type=\"number\" name=\"limit\" min=\"1\" max=\"50\" value=\"10\" required></label>",
    );
    html.push_str("<label>Publisher<select name=\"source\"><option value=\"\">All sources</option><option value=\"npr\">NPR</option><option value=\"bbc\">BBC</option><option value=\"cnn\">CNN</option></select></label>");
    html.push_str("<label class=\"field\"><span>Context</span><span><input type=\"checkbox\" name=\"use_body\" value=\"true\"> Include captured body</span></label>");
    html.push_str(
        "<button class=\"button\" type=\"submit\">Analyze pending</button></form></section>",
    );
}

fn render_sources(html: &mut String, snapshot: &DashboardSnapshot) {
    html.push_str("<section class=\"source-grid\" aria-label=\"Publisher health\">");
    if snapshot.sources.is_empty() {
        html.push_str("<article class=\"source-card empty\">No sources are configured.</article>");
    } else {
        for source in &snapshot.sources {
            html.push_str("<article class=\"source-card\"><div class=\"source-card-head\"><h3>");
            html.push_str(&escape_html(&source.name));
            html.push_str("</h3><span class=\"badge");
            if source.status.to_ascii_lowercase().contains("error") {
                html.push_str(" alert");
            } else if source.status == "polling" {
                html.push_str(" warn");
            }
            html.push_str("\">");
            html.push_str(&escape_html(&source.status));
            html.push_str("</span></div><p>");
            if let Some(url) = safe_publisher_url(&source.name, &source.endpoint) {
                html.push_str("<a href=\"");
                html.push_str(&escape_html(url));
                html.push_str("\" target=\"_blank\" rel=\"noopener noreferrer\">");
                html.push_str(&escape_html(&source.endpoint));
                html.push_str("</a>");
            } else {
                html.push_str(&escape_html(&source.endpoint));
            }
            html.push_str("</p><div class=\"source-meta\"><span>");
            html.push_str(&escape_html(&source.collection_method));
            html.push_str("</span><span>");
            html.push_str(&source.article_count.to_string());
            html.push_str(
                " articles</span></div><div class=\"source-meta\"><span>Last seen</span><span>",
            );
            html.push_str(&escape_html(source.last_seen_at.as_deref().unwrap_or("—")));
            html.push_str("</span></div>");
            if let Some(error) = source
                .last_error
                .as_deref()
                .filter(|value| !value.is_empty())
            {
                html.push_str("<div class=\"subtext\" role=\"status\">");
                html.push_str(&escape_html(error));
                html.push_str("</div>");
            }
            html.push_str("</article>");
        }
    }
    html.push_str("</section>");
}

fn render_content(html: &mut String, snapshot: &DashboardSnapshot) {
    html.push_str("<section class=\"main-grid\"><div class=\"column\">");
    render_articles(html, snapshot);
    render_analytics(html, snapshot);
    render_ipp_layers(html);
    html.push_str("</div><aside class=\"column\">");
    render_alerts(html, snapshot);
    render_deep_dives(html, snapshot);
    render_agent_runs(html, snapshot);
    render_activity(html, snapshot);
    html.push_str("</aside></section>");
}

fn render_articles(html: &mut String, snapshot: &DashboardSnapshot) {
    html.push_str("<section id=\"news\" class=\"panel\"><div class=\"panel-head\"><div>");
    html.push_str("<h2>News feed</h2><div class=\"panel-subtitle\">Showing ");
    html.push_str(&snapshot.articles.len().to_string());
    html.push_str(" of ");
    html.push_str(&snapshot.total_filtered.to_string());
    html.push_str(" matching records · page size 30</div></div><a class=\"button secondary compact\" href=\"/api/v1/export/csv?limit=100&amp;offset=0\">Export CSV · page 1</a></div>");
    html.push_str("<form class=\"filter-bar csv-export\" method=\"get\" action=\"/api/v1/export/csv\"><label>CSV offset");
    html.push_str("<input type=\"number\" name=\"offset\" min=\"0\" step=\"100\" value=\"0\" required></label>");
    html.push_str("<input type=\"hidden\" name=\"limit\" value=\"100\">");
    if let Some(source) = snapshot.source_filter.as_deref() {
        html.push_str("<input type=\"hidden\" name=\"source\" value=\"");
        html.push_str(&escape_html(source));
        html.push_str("\">");
    }
    html.push_str("<button class=\"button secondary\" type=\"submit\">Download CSV page</button>");
    html.push_str("<span class=\"subtext\">100 analyzed rows per page; follow the response's next-offset link to export all rows.</span></form>");

    html.push_str("<form class=\"filter-bar\" method=\"get\" action=\"/\"><label>Search headlines or snippets");
    html.push_str("<input name=\"q\" type=\"search\" maxlength=\"120\" placeholder=\"e.g. climate, elections\" value=\"");
    html.push_str(&escape_html(&snapshot.search_query));
    html.push_str("\"></label><label>Publisher<select name=\"source\">");
    html.push_str("<option value=\"\">All sources</option>");
    for (code, label) in [("npr", "NPR"), ("bbc", "BBC"), ("cnn", "CNN")] {
        html.push_str("<option value=\"");
        html.push_str(code);
        html.push('"');
        if snapshot.source_filter.as_deref() == Some(code) {
            html.push_str(" selected");
        }
        html.push('>');
        html.push_str(label);
        html.push_str("</option>");
    }
    html.push_str("</select></label><label>Sort<select name=\"sort\">");
    for (value, label) in [
        ("newest", "Newest first"),
        ("oldest", "Oldest first"),
        ("urgency", "Highest urgency"),
    ] {
        html.push_str("<option value=\"");
        html.push_str(value);
        html.push('"');
        if snapshot.sort == value {
            html.push_str(" selected");
        }
        html.push('>');
        html.push_str(label);
        html.push_str("</option>");
    }
    html.push_str("</select></label><input type=\"hidden\" name=\"page\" value=\"1\">");
    html.push_str("<button class=\"button\" type=\"submit\">Apply filters</button>");
    html.push_str("<a class=\"button secondary\" href=\"/\">Clear</a></form>");

    html.push_str("<div class=\"table-wrap\"><table><thead><tr>");
    html.push_str("<th>Publisher</th><th>Headline and context</th><th>Captured</th><th>Analysis</th><th>Body</th><th>Deep dive</th>");
    html.push_str("</tr></thead><tbody>");
    if snapshot.articles.is_empty() {
        html.push_str("<tr><td colspan=\"6\"><div class=\"empty\">No stories match this view. Start the collector or adjust the filters.</div></td></tr>");
    } else {
        for article in &snapshot.articles {
            html.push_str("<tr><td><span class=\"badge\">");
            html.push_str(&escape_html(&article.source.to_uppercase()));
            html.push_str("</span>");
            if let Some(urgency) = article.alert_urgency {
                html.push_str("<div class=\"subtext\"><span class=\"badge alert\">");
                html.push_str(&urgency.to_string());
                html.push_str("/10</span></div>");
            }
            html.push_str("</td><td class=\"headline-cell\">");
            if let Some(url) = safe_publisher_url(&article.source, &article.url) {
                html.push_str("<a href=\"");
                html.push_str(&escape_html(url));
                html.push_str("\" target=\"_blank\" rel=\"noopener noreferrer\">");
                html.push_str(&escape_html(&article.title));
                html.push_str("</a>");
            } else {
                html.push_str(&escape_html(&article.title));
            }
            if let Some(summary) = article.summary.as_deref().filter(|value| !value.is_empty()) {
                html.push_str("<span class=\"subtext\">");
                html.push_str(&escape_html(summary));
                html.push_str("</span>");
            }
            if let Some(topics) = article.topics.as_deref().filter(|value| !value.is_empty()) {
                html.push_str("<span class=\"subtext\">Topics · ");
                html.push_str(&escape_html(topics));
                html.push_str("</span>");
            }
            let context = article
                .body_excerpt
                .as_deref()
                .filter(|value| !value.is_empty())
                .or(article.snippet.as_deref().filter(|value| !value.is_empty()));
            if let Some(context) = context {
                html.push_str(
                    "<details class=\"context\"><summary>Read captured context</summary><p>",
                );
                html.push_str(&escape_html(context));
                html.push_str("</p></details>");
            }
            html.push_str("</td><td>");
            html.push_str(&escape_html(&article.first_seen_at));
            if let Some(published) = article.published_at.as_deref() {
                html.push_str("<span class=\"subtext\">Published · ");
                html.push_str(&escape_html(published));
                html.push_str("</span>");
            }
            html.push_str("</td><td>");
            html.push_str(&sentiment_badge(article.sentiment.as_deref()));
            html.push_str("</td><td>");
            if article.has_body {
                html.push_str("<span class=\"badge\">captured</span>");
                html.push_str("<a class=\"button secondary compact\" href=\"/api/v1/articles/");
                html.push_str(&article.id.to_string());
                html.push_str(
                    "/body\" target=\"_blank\" rel=\"noopener noreferrer\">Read full body</a>",
                );
            } else {
                html.push_str("<span class=\"badge warn\">pending</span>");
            }
            html.push_str("</td><td>");
            if article.has_body && snapshot.ai_configured {
                html.push_str("<form method=\"post\" action=\"/api/v1/articles/deep-dive\">");
                html.push_str("<input type=\"hidden\" name=\"article_id\" value=\"");
                html.push_str(&article.id.to_string());
                html.push_str("\"><button class=\"button secondary compact\" type=\"submit\">Deep-dive</button></form>");
            } else if article.has_body {
                html.push_str("<span class=\"badge warn\">AI not configured</span>");
            } else {
                html.push_str("<span class=\"subtext\">Body required</span>");
            }
            html.push_str("</td></tr>");
        }
    }
    html.push_str("</tbody></table></div>");

    html.push_str("<div class=\"pagination\"><span>Page ");
    html.push_str(&snapshot.page.to_string());
    html.push_str(" of ");
    html.push_str(&snapshot.page_count.max(1).to_string());
    html.push_str("</span><div>");
    if snapshot.page > 1 {
        html.push_str("<a class=\"button secondary compact\" href=\"");
        html.push_str(&escape_html(&dashboard_url(snapshot, snapshot.page - 1)));
        html.push_str("\">← Previous</a>");
    }
    if snapshot.page < snapshot.page_count {
        html.push_str("<a class=\"button secondary compact\" href=\"");
        html.push_str(&escape_html(&dashboard_url(snapshot, snapshot.page + 1)));
        html.push_str("\">Next →</a>");
    }
    html.push_str("</div></div></section>");
}

fn render_analytics(html: &mut String, snapshot: &DashboardSnapshot) {
    html.push_str("<section id=\"analytics\" class=\"panel\"><div class=\"panel-head\"><div>");
    html.push_str("<h2>Sentiment and topic analytics</h2><div class=\"panel-subtitle\">AI-derived categories · validate against original reporting</div>");
    html.push_str(
        "</div><span class=\"badge warn\">MODEL OUTPUT</span></div><div class=\"panel-body\">",
    );
    html.push_str(
        "<div class=\"chart-grid\"><article class=\"chart-card\"><h3>Overall sentiment + publisher breakdown</h3>",
    );
    html.push_str("<img src=\"/api/v1/charts/sentiment.svg\" alt=\"Overall sentiment distribution and sentiment breakdown by publisher\"></article>");
    html.push_str("<article class=\"chart-card\"><h3>Most frequent topics</h3>");
    html.push_str("<img src=\"/api/v1/charts/topics.svg\" alt=\"Most frequent AI-assigned topics\"></article></div>");
    html.push_str(
        "<div class=\"chart-grid\"><article class=\"chart-card\"><h3>Articles first seen per hour · all history</h3>",
    );
    html.push_str("<img src=\"/api/v1/charts/hourly.svg\" alt=\"Hourly article counts by publisher across all stored history\"></article>");
    html.push_str(
        "<article class=\"chart-card\"><h3>Title keyword frequency · all stored titles</h3>",
    );
    html.push_str("<img src=\"/api/v1/charts/keywords.svg\" alt=\"Most frequent words across all stored article headlines\"></article></div>");
    html.push_str("<div class=\"analytics-grid\"><div><div class=\"label\">Sentiment totals</div><div class=\"summary-list\">");
    if snapshot.sentiments.is_empty() {
        html.push_str("<div class=\"empty\">No analyzed sentiment yet.</div>");
    } else {
        for item in &snapshot.sentiments {
            html.push_str("<div class=\"summary-row\"><span>");
            html.push_str(&escape_html(&item.label));
            html.push_str("</span><span>");
            html.push_str(&item.count.to_string());
            html.push_str("</span></div>");
        }
    }
    html.push_str(
        "</div></div><div><div class=\"label\">Top topics</div><div class=\"summary-list\">",
    );
    if snapshot.top_topics.is_empty() {
        html.push_str("<div class=\"empty\">No topic tags yet.</div>");
    } else {
        for item in snapshot.top_topics.iter().take(20) {
            html.push_str("<div class=\"summary-row\"><span>");
            html.push_str(&escape_html(&item.label));
            html.push_str("</span><span>");
            html.push_str(&item.count.to_string());
            html.push_str("</span></div>");
        }
    }
    html.push_str("</div></div></div></div></section>");
}

fn render_alerts(html: &mut String, snapshot: &DashboardSnapshot) {
    html.push_str("<section id=\"alerts\" class=\"panel\"><div class=\"panel-head\"><div>");
    html.push_str("<h2>Recent high alerts</h2><div class=\"panel-subtitle\">Up to 50 recent persisted alerts · fixed urgency threshold ≥ 7/10 · review source before action</div>");
    html.push_str("</div><span class=\"badge alert\">");
    html.push_str(&snapshot.counts.high_alerts.to_string());
    html.push_str(" HIGH</span></div><div class=\"panel-body\"><div class=\"alert-list\">");
    if snapshot.alerts.is_empty() {
        html.push_str("<div class=\"empty\">No persisted high-urgency alerts. Start alerts or run a check.</div>");
    } else {
        for alert in &snapshot.alerts {
            html.push_str("<article class=\"alert-row\"><strong><span class=\"badge alert\">");
            html.push_str(&alert.urgency.to_string());
            html.push_str("/10</span> ");
            if let Some(url) = safe_publisher_url(&alert.source, &alert.url) {
                html.push_str("<a href=\"");
                html.push_str(&escape_html(url));
                html.push_str("\" target=\"_blank\" rel=\"noopener noreferrer\">");
                html.push_str(&escape_html(&alert.title));
                html.push_str("</a>");
            } else {
                html.push_str(&escape_html(&alert.title));
            }
            html.push_str("</strong><small>");
            html.push_str(&escape_html(&alert.reason));
            html.push_str("</small><small>");
            html.push_str(&escape_html(&alert.checked_at));
            html.push_str(" · ");
            html.push_str(&escape_html(&alert.source.to_uppercase()));
            html.push_str("</small></article>");
        }
    }
    html.push_str("</div></div></section>");
}

fn render_deep_dives(html: &mut String, snapshot: &DashboardSnapshot) {
    html.push_str("<section id=\"deep-dives\" class=\"panel\"><div class=\"panel-head\"><div>");
    html.push_str("<h2>Deep-dive analysis</h2><div class=\"panel-subtitle\">Explicit action sends up to 4,000 captured body characters to the configured AI provider.</div></div>");
    html.push_str("<span class=\"badge\">");
    html.push_str(&snapshot.deep_dives.len().to_string());
    html.push_str(" RECENT</span></div><div class=\"panel-body\"><div class=\"deep-dive-list\">");
    if snapshot.deep_dives.is_empty() {
        html.push_str("<div class=\"empty\">No deep dives recorded. Run one from a captured article body in the news feed.</div>");
    } else {
        for result in &snapshot.deep_dives {
            html.push_str("<details class=\"deep-dive\"><summary><span class=\"badge\">");
            html.push_str(&escape_html(&result.source.to_uppercase()));
            html.push_str("</span> ");
            if let Some(url) = safe_publisher_url(&result.source, &result.url) {
                html.push_str("<a href=\"");
                html.push_str(&escape_html(url));
                html.push_str("\" target=\"_blank\" rel=\"noopener noreferrer\">");
                html.push_str(&escape_html(&result.title));
                html.push_str("</a>");
            } else {
                html.push_str(&escape_html(&result.title));
            }
            html.push_str("<span class=\"subtext\">");
            html.push_str(&escape_html(&result.created_at));
            html.push_str(" · ");
            html.push_str(&escape_html(&result.model));
            html.push_str("</span></summary><div class=\"deep-dive-content\">");
            html.push_str(
                "<div class=\"deep-dive-field\"><span class=\"label\">Detailed summary</span><p>",
            );
            html.push_str(&escape_html(&result.summary));
            html.push_str("</p></div><div class=\"deep-dive-field\"><span class=\"label\">Sentiment</span><p>");
            html.push_str(&sentiment_badge(Some(&result.sentiment)));
            html.push_str("</p></div><div class=\"deep-dive-field\"><span class=\"label\">Key entities</span><ul>");
            if result.key_entities.is_empty() {
                html.push_str("<li>None identified</li>");
            } else {
                for entity in &result.key_entities {
                    html.push_str("<li>");
                    html.push_str(&escape_html(entity));
                    html.push_str("</li>");
                }
            }
            html.push_str("</ul></div><div class=\"deep-dive-field\"><span class=\"label\">Main themes</span><ul>");
            if result.themes.is_empty() {
                html.push_str("<li>None identified</li>");
            } else {
                for theme in &result.themes {
                    html.push_str("<li>");
                    html.push_str(&escape_html(theme));
                    html.push_str("</li>");
                }
            }
            html.push_str("</ul></div><div class=\"deep-dive-field\"><span class=\"label\">Model bias assessment · verify independently</span><p>");
            html.push_str(&escape_html(&result.bias_assessment));
            html.push_str("</p></div></div></details>");
        }
    }
    html.push_str("</div></div></section>");
}

fn render_agent_runs(html: &mut String, snapshot: &DashboardSnapshot) {
    html.push_str("<section id=\"agent-runs\" class=\"panel\"><div class=\"panel-head\"><div>");
    html.push_str("<h2>Agent run ledger</h2><div class=\"panel-subtitle\">Persistent bounded analysis/urgency cycles</div></div>");
    html.push_str("<span class=\"badge\">");
    html.push_str(&snapshot.counts.agent_runs_today.to_string());
    html.push_str(" TODAY</span></div><div class=\"panel-body\"><div class=\"run-list\">");
    if snapshot.agent_runs.is_empty() {
        html.push_str("<div class=\"empty\">No agent cycles recorded. Run one cycle or start the agent worker.</div>");
    } else {
        for run in &snapshot.agent_runs {
            html.push_str("<article class=\"run-row\"><div><strong>");
            html.push_str(&escape_html(&run.status.to_uppercase()));
            html.push_str("</strong><small>");
            html.push_str(&escape_html(&run.started_at));
            html.push_str(" · ");
            html.push_str(&escape_html(&run.run_id));
            if let Some(error) = run.error.as_deref().filter(|value| !value.is_empty()) {
                html.push_str("<br>");
                html.push_str(&escape_html(error));
            }
            html.push_str("</small></div><div class=\"run-counts\">");
            html.push_str(&format!(
                "{} analyzed<br>{} urgency · {} high",
                run.analyzed, run.alerts_checked, run.high_alerts
            ));
            html.push_str("</div></article>");
        }
    }
    html.push_str("</div></div></section>");
}

fn render_activity(html: &mut String, snapshot: &DashboardSnapshot) {
    html.push_str("<section id=\"activity\" class=\"panel\"><div class=\"panel-head\"><div>");
    html.push_str("<h2>Activity and audit summary</h2><div class=\"panel-subtitle\">Persisted operational events · summary level</div></div>");
    html.push_str("<span class=\"badge\">L8 · LOGGED</span></div><div class=\"panel-body\"><div class=\"activity-list\">");
    if snapshot.activity.is_empty() {
        html.push_str("<div class=\"empty\">No recent activity has been recorded.</div>");
    } else {
        for event in &snapshot.activity {
            html.push_str("<div class=\"activity-row\"><span class=\"activity-level");
            match event.level.to_ascii_lowercase().as_str() {
                "error" | "alert" => html.push_str(" error"),
                "warn" => html.push_str(" warn"),
                _ => {}
            }
            html.push_str("\">");
            html.push_str(&escape_html(&event.level));
            html.push_str("</span><div>");
            html.push_str(&escape_html(&event.message));
            html.push_str("<small>");
            html.push_str(&escape_html(&event.at));
            html.push_str("</small></div></div>");
        }
    }
    html.push_str("</div></div></section>");
}

fn render_ipp_layers(html: &mut String) {
    html.push_str("<section class=\"panel\"><div class=\"panel-head\"><div>");
    html.push_str("<h2>IPP information map</h2><div class=\"panel-subtitle\">Contracts and responsibilities · no concrete external IPP partners</div>");
    html.push_str("</div><span class=\"badge\">IPP 0.3.0</span></div><div class=\"panel-body\">");
    html.push_str("<div class=\"flow\">");
    for (symbol, title, description) in [
        (
            "F",
            "Declaration",
            "Channel contracts and zero-edge capability declaration",
        ),
        (
            "Γ",
            "Constructor",
            "External binding is a deployment dependency, not an installed partner",
        ),
        (
            "Ω",
            "Object",
            "Rust polling, storage, enrichment, analysis, and triage",
        ),
        (
            "Ξ",
            "Executor",
            "Bounded commands, validation, routing, and typed outcomes",
        ),
    ] {
        html.push_str("<div class=\"flow-item\"><strong>");
        html.push_str(symbol);
        html.push_str(" · ");
        html.push_str(title);
        html.push_str("</strong><span>");
        html.push_str(&escape_html(description));
        html.push_str("</span></div>");
    }
    html.push_str("</div><div class=\"layers\">");
    for (layer, name, description) in [
        ("L1", "Payload", "headline, snippet, body"),
        ("L2", "Metadata", "publisher and timestamps"),
        ("L3", "Control", "origin and invocation"),
        ("L4", "Routing", "fixed HTTPS publishers"),
        ("L5", "Integrity", "bounded parsers and validation"),
        ("L6", "Schema", "typed command and article contracts"),
        ("L7", "Policy", "timeouts, batches, daily call budget"),
        ("L8", "Provenance", "persistent summary events and runs"),
        ("L9", "Error", "typed failures and partial source errors"),
        ("L10", "Topology", "zero required external IPP edges"),
    ] {
        html.push_str("<div class=\"layer\"><b>");
        html.push_str(layer);
        html.push_str(" · ");
        html.push_str(name);
        html.push_str("</b><span>");
        html.push_str(&escape_html(description));
        html.push_str("</span></div>");
    }
    html.push_str("</div></div></section>");
}

fn sentiment_badge(sentiment: Option<&str>) -> String {
    match sentiment {
        Some("positive") => "<span class=\"badge\">positive</span>".to_owned(),
        Some("negative") => "<span class=\"badge alert\">negative</span>".to_owned(),
        Some("mixed") => "<span class=\"badge warn\">mixed</span>".to_owned(),
        Some("neutral") => "<span class=\"badge\">neutral</span>".to_owned(),
        Some(value) => format!("<span class=\"badge warn\">{}</span>", escape_html(value)),
        None => "<span class=\"badge warn\">pending</span>".to_owned(),
    }
}

fn safe_publisher_url<'a>(source: &str, value: &'a str) -> Option<&'a str> {
    let value = value.trim();
    let host = value
        .strip_prefix("https://")?
        .split(['/', '?', '#'])
        .next()?;
    let host = host.split(':').next()?.to_ascii_lowercase();
    let source = source.to_ascii_lowercase();
    let allowed = match source.as_str() {
        "npr" => host == "npr.org" || host.ends_with(".npr.org"),
        "bbc" => {
            host == "bbc.co.uk"
                || host.ends_with(".bbc.co.uk")
                || host == "bbc.com"
                || host.ends_with(".bbc.com")
                || host == "bbci.co.uk"
                || host.ends_with(".bbci.co.uk")
        }
        "cnn" => host == "cnn.com" || host.ends_with(".cnn.com"),
        _ => false,
    };
    allowed.then_some(value)
}

fn dashboard_url(snapshot: &DashboardSnapshot, page: u32) -> String {
    let mut values = vec![("page", page.to_string())];
    if !snapshot.search_query.is_empty() {
        values.push(("q", snapshot.search_query.clone()));
    }
    if let Some(source) = snapshot.source_filter.as_ref() {
        values.push(("source", source.clone()));
    }
    if snapshot.sort != "newest" {
        values.push(("sort", snapshot.sort.clone()));
    }
    let query = values
        .into_iter()
        .map(|(key, value)| format!("{key}={}", encode_query(&value)))
        .collect::<Vec<_>>()
        .join("&");
    format!("/?{query}")
}

fn encode_query(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn escape_xml(value: &str) -> String {
    escape_html(value)
}

pub fn render_sentiment_chart(
    sentiments: &[NamedCountView],
    by_source: &[(String, Vec<NamedCountView>)],
) -> String {
    let palette = [
        ("positive", "#176657"),
        ("negative", "#a63d37"),
        ("neutral", "#71847a"),
        ("mixed", "#b9812e"),
        ("unknown", "#a3ada6"),
    ];
    let width = 760;
    let row_height = 30;
    let height = 88 + by_source.len().max(1) * row_height;
    let max = by_source
        .iter()
        .flat_map(|(_, counts)| counts.iter())
        .map(|count| count.count)
        .max()
        .unwrap_or(1)
        .max(1);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-label=\"Overall sentiment distribution and sentiment by publisher\" viewBox=\"0 0 {width} {height}\" class=\"chart-svg\">"
    );
    svg.push_str("<rect width=\"100%\" height=\"100%\" rx=\"8\" fill=\"#ffffff\"/>");
    if sentiments.is_empty() {
        svg.push_str("<text x=\"18\" y=\"23\" fill=\"#74807b\" font-family=\"sans-serif\" font-size=\"11\">Overall · no analyzed articles</text>");
    } else {
        let overall = sentiments
            .iter()
            .map(|count| format!("{} {}", count.label, count.count))
            .collect::<Vec<_>>()
            .join(" · ");
        svg.push_str(&format!(
            "<text x=\"18\" y=\"23\" fill=\"#74807b\" font-family=\"sans-serif\" font-size=\"11\">Overall · {}</text>",
            escape_xml(&overall)
        ));
    }
    let overall_total = sentiments.iter().map(|count| count.count).sum::<u64>();
    if overall_total > 0 {
        let center_x = 674.0_f64;
        let center_y = 82.0_f64;
        let radius = 27.0_f64;
        let circumference = 2.0 * std::f64::consts::PI * radius;
        let mut offset = 0.0_f64;
        for (label, color) in palette {
            let count = sentiments
                .iter()
                .filter(|entry| entry.label.eq_ignore_ascii_case(label))
                .map(|entry| entry.count)
                .sum::<u64>();
            if count == 0 {
                continue;
            }
            let segment = circumference * count as f64 / overall_total as f64;
            svg.push_str(&format!(
                "<circle cx=\"{center_x:.1}\" cy=\"{center_y:.1}\" r=\"{radius:.1}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"13\" stroke-dasharray=\"{segment:.2} {:.2}\" stroke-dashoffset=\"-{offset:.2}\" transform=\"rotate(-90 {center_x:.1} {center_y:.1})\"/>",
                circumference - segment
            ));
            offset += segment;
        }
        svg.push_str(&format!(
            "<text x=\"{center_x:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"#202d29\" font-family=\"sans-serif\" font-size=\"13\" font-weight=\"700\">{overall_total}</text>",
            center_y + 4.0
        ));
        svg.push_str(&format!(
            "<text x=\"{center_x:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"#74807b\" font-family=\"sans-serif\" font-size=\"8\">ARTICLES</text>",
            center_y + 15.0
        ));
    }
    let mut y = 52;
    if by_source.is_empty() {
        svg.push_str("<text x=\"24\" y=\"42\" fill=\"#74807b\" font-family=\"sans-serif\" font-size=\"13\">No sentiment results yet.</text>");
    } else {
        for (source, counts) in by_source {
            svg.push_str(&format!(
                "<text x=\"18\" y=\"{}\" fill=\"#41534a\" font-family=\"sans-serif\" font-size=\"12\" font-weight=\"600\">{}</text>",
                y + 13,
                escape_xml(source)
            ));
            let total = counts.iter().map(|count| count.count).sum::<u64>();
            let mut x = 95.0_f64;
            let available = 500.0_f64;
            let total_width = if total == 0 {
                0.0
            } else {
                (total as f64 / max as f64 * available).min(available)
            };
            for (label, color) in palette {
                let count = counts
                    .iter()
                    .find(|count| count.label.eq_ignore_ascii_case(label))
                    .map(|count| count.count)
                    .unwrap_or(0);
                if count == 0 || total == 0 {
                    continue;
                }
                let segment_width = total_width * count as f64 / total as f64;
                svg.push_str(&format!(
                    "<rect x=\"{x:.1}\" y=\"{y}\" width=\"{segment_width:.1}\" height=\"18\" rx=\"3\" fill=\"{color}\"/>"
                ));
                x += segment_width;
            }
            svg.push_str(&format!(
                "<text x=\"{}\" y=\"{}\" fill=\"#74807b\" font-family=\"sans-serif\" font-size=\"11\">{total}</text>",
                x + 8.0,
                y + 13
            ));
            y += row_height;
        }
    }
    let legend_y = height - 12;
    let mut legend_x = 18;
    for (label, color) in palette {
        svg.push_str(&format!(
            "<circle cx=\"{legend_x}\" cy=\"{legend_y}\" r=\"4\" fill=\"{color}\"/><text x=\"{}\" y=\"{}\" fill=\"#66746f\" font-family=\"sans-serif\" font-size=\"10\">{}</text>",
            legend_x + 8,
            legend_y + 3,
            label
        ));
        legend_x += 120;
    }
    svg.push_str("</svg>");
    svg
}

pub fn render_topic_chart(topics: &[NamedCountView]) -> String {
    let width = 760;
    let row_height = 23;
    let rows = topics.iter().take(20).collect::<Vec<_>>();
    let height = 50 + rows.len().max(1) * row_height;
    let max = rows
        .iter()
        .map(|topic| topic.count)
        .max()
        .unwrap_or(1)
        .max(1);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-label=\"Most frequent topics\" viewBox=\"0 0 {width} {height}\" class=\"chart-svg\">"
    );
    svg.push_str("<rect width=\"100%\" height=\"100%\" rx=\"8\" fill=\"#ffffff\"/>");
    if rows.is_empty() {
        svg.push_str("<text x=\"18\" y=\"36\" fill=\"#74807b\" font-family=\"sans-serif\" font-size=\"13\">No topic tags yet.</text>");
    } else {
        for (index, topic) in rows.iter().enumerate() {
            let y = 18 + index as usize * row_height;
            let bar_width = (topic.count as f64 / max as f64 * 390.0).max(2.0);
            svg.push_str(&format!(
                "<text x=\"16\" y=\"{}\" fill=\"#41534a\" font-family=\"sans-serif\" font-size=\"11\">{}</text>",
                y + 12,
                escape_xml(&topic.label)
            ));
            svg.push_str(&format!(
                "<rect x=\"250\" y=\"{y}\" width=\"{bar_width:.1}\" height=\"15\" rx=\"3\" fill=\"#176657\"/>"
            ));
            svg.push_str(&format!(
                "<text x=\"{}\" y=\"{}\" fill=\"#66746f\" font-family=\"sans-serif\" font-size=\"10\">{}</text>",
                258.0 + bar_width,
                y + 12,
                topic.count
            ));
        }
    }
    svg.push_str("</svg>");
    svg
}

pub fn render_hourly_chart(counts: &[HourlyCountView]) -> String {
    let hours = counts
        .iter()
        .map(|entry| entry.hour.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    if hours.is_empty() {
        return "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-label=\"Hourly article counts, all stored history\" viewBox=\"0 0 760 48\"><text x=\"12\" y=\"28\" fill=\"#74807b\" font-family=\"sans-serif\" font-size=\"13\">No article history is available.</text></svg>".to_owned();
    }

    let values = counts
        .iter()
        .map(|entry| ((entry.source.as_str(), entry.hour.as_str()), entry.count))
        .collect::<BTreeMap<_, _>>();
    let maximum = counts
        .iter()
        .map(|entry| entry.count)
        .max()
        .unwrap_or(1)
        .max(1);
    let width = 760.0_f64;
    let height = 220.0_f64;
    let left = 42.0_f64;
    let right = 18.0_f64;
    let top = 18.0_f64;
    let bottom = 38.0_f64;
    let plot_width = width - left - right;
    let plot_height = height - top - bottom;
    let palette = [("npr", "#176657"), ("bbc", "#b9812e"), ("cnn", "#536e91")];
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-label=\"Hourly article counts by publisher, all stored history\" viewBox=\"0 0 {width:.0} {height:.0}\" class=\"chart-svg\">"
    );
    svg.push_str("<rect width=\"100%\" height=\"100%\" rx=\"8\" fill=\"#ffffff\"/>");
    for step in 0..=4 {
        let fraction = step as f64 / 4.0;
        let y = top + plot_height * fraction;
        let value = (maximum as f64 * (1.0 - fraction)).round() as u64;
        svg.push_str(&format!(
            "<line x1=\"{left:.1}\" y1=\"{y:.1}\" x2=\"{:.1}\" y2=\"{y:.1}\" stroke=\"#e6ece7\" stroke-width=\"1\"/><text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" fill=\"#74807b\" font-family=\"sans-serif\" font-size=\"9\">{value}</text>",
            width - right,
            left - 7.0,
            y + 3.0
        ));
    }

    for (source, color) in palette {
        let points = hours
            .iter()
            .enumerate()
            .map(|(index, hour)| {
                let count = values
                    .get(&(source, hour.as_str()))
                    .copied()
                    .unwrap_or_default();
                let x = if hours.len() == 1 {
                    left + plot_width / 2.0
                } else {
                    left + plot_width * index as f64 / (hours.len() - 1) as f64
                };
                let y = top + plot_height * (1.0 - count as f64 / maximum as f64);
                (x, y, count)
            })
            .collect::<Vec<_>>();
        let path = points
            .iter()
            .enumerate()
            .map(|(index, (x, y, _))| {
                format!("{} {x:.1},{y:.1}", if index == 0 { "M" } else { "L" })
            })
            .collect::<Vec<_>>()
            .join(" ");
        svg.push_str(&format!(
            "<path d=\"{path}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"
        ));
        for (x, y, _) in points {
            svg.push_str(&format!(
                "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"2.5\" fill=\"{color}\"/>"
            ));
        }
    }

    let label_step = (hours.len() / 5).max(1);
    for (index, hour) in hours.iter().enumerate() {
        if index % label_step != 0 && index + 1 != hours.len() {
            continue;
        }
        let x = if hours.len() == 1 {
            left + plot_width / 2.0
        } else {
            left + plot_width * index as f64 / (hours.len() - 1) as f64
        };
        let label = hour.chars().take(13).collect::<String>().replace('T', " ");
        svg.push_str(&format!(
            "<text x=\"{x:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"#74807b\" font-family=\"sans-serif\" font-size=\"9\">{}</text>",
            height - 19.0,
            escape_xml(&label)
        ));
    }
    let mut legend_x = left;
    for (source, color) in palette {
        svg.push_str(&format!(
            "<circle cx=\"{legend_x:.1}\" cy=\"{:.1}\" r=\"3.5\" fill=\"{color}\"/><text x=\"{:.1}\" y=\"{:.1}\" fill=\"#66746f\" font-family=\"sans-serif\" font-size=\"9\">{}</text>",
            height - 5.0,
            legend_x + 7.0,
            height - 2.0,
            escape_xml(&source.to_uppercase())
        ));
        legend_x += 56.0;
    }
    svg.push_str("</svg>");
    svg
}

pub fn render_title_keyword_chart(keywords: &[NamedCountView]) -> String {
    let rows = keywords.iter().take(30).collect::<Vec<_>>();
    if rows.is_empty() {
        return "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-label=\"Frequent headline keywords\" viewBox=\"0 0 760 48\"><text x=\"12\" y=\"28\" fill=\"#74807b\" font-family=\"sans-serif\" font-size=\"13\">No headline keywords yet.</text></svg>".to_owned();
    }
    let width = 760.0_f64;
    let row_height = 19.0_f64;
    let height = 30.0 + row_height * rows.len() as f64;
    let label_x = 12.0_f64;
    let bar_x = 192.0_f64;
    let max_bar_width = 480.0_f64;
    let maximum = rows.iter().map(|row| row.count).max().unwrap_or(1).max(1);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-label=\"Top headline keywords, latest article titles\" viewBox=\"0 0 {width:.0} {height:.0}\" class=\"chart-svg\">"
    );
    svg.push_str("<rect width=\"100%\" height=\"100%\" rx=\"8\" fill=\"#ffffff\"/>");
    for (index, keyword) in rows.iter().enumerate() {
        let y = 12.0 + row_height * index as f64;
        let bar_width = (keyword.count as f64 / maximum as f64 * max_bar_width).max(2.0);
        let label = truncate_label(&keyword.label, 25);
        svg.push_str(&format!(
            "<text x=\"{label_x:.1}\" y=\"{:.1}\" fill=\"#41534a\" font-family=\"sans-serif\" font-size=\"10\">{}</text>",
            y + 11.0,
            escape_xml(&label)
        ));
        svg.push_str(&format!(
            "<rect x=\"{bar_x:.1}\" y=\"{y:.1}\" width=\"{bar_width:.1}\" height=\"12\" rx=\"3\" fill=\"#176657\"/>"
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#66746f\" font-family=\"sans-serif\" font-size=\"9\">{}</text>",
            bar_x + bar_width + 6.0,
            y + 10.0,
            keyword.count
        ));
    }
    svg.push_str("</svg>");
    svg
}

fn truncate_label(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let prefix = chars.by_ref().take(max_chars).collect::<String>();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_complete_iws_dashboard_controls_and_empty_states() {
        let snapshot = DashboardSnapshot {
            node_id: "iws.arsenal.news_monitor".to_owned(),
            service_state: "ready".to_owned(),
            page: 1,
            page_count: 1,
            sort: "newest".to_owned(),
            fetcher: WorkerView {
                running: true,
                interval_seconds: Some(60),
                instance_id: Some("worker-instance".to_owned()),
                process_id: Some(321),
                controller: Some("cli".to_owned()),
                last_heartbeat_at: Some("2026-11-27T23:00:00Z".to_owned()),
                expires_at: Some("2026-11-27T23:00:45Z".to_owned()),
            },
            ..DashboardSnapshot::default()
        };
        let page = render_dashboard(&snapshot);
        for expected in [
            "Information Welfare System",
            "Integrated news agent",
            "/api/v1/agent/start",
            "/api/v1/alerts/start",
            "/api/v1/sentiment/start",
            "Run cycle",
            "Deep-dive",
            "captured body characters",
            "/api/v1/charts/sentiment.svg",
            "/api/v1/charts/topics.svg",
            "Manual analysis",
            "name=\"source\"",
            "name=\"use_body\"",
            "/api/v1/charts/hourly.svg",
            "/api/v1/charts/keywords.svg",
            "Start server-managed",
            "Stop server-managed",
            "Independent CLI process",
            "Ctrl+C in its terminal",
            "PID 321",
            "Last heartbeat",
            "Lease expires",
            "No stories match this view",
            "Deep-dive analysis",
            "deep-dive",
            "F",
            "Γ",
            "Ω",
            "Ξ",
            "L10",
        ] {
            assert!(page.contains(expected), "dashboard missing {expected}");
        }
        assert!(!page.contains("action=\"/api/v1/fetch/start\""));
        assert!(!page.contains("action=\"/api/v1/fetch/stop\""));
        assert!(page.contains(
            "button class=\"button secondary\" type=\"button\" disabled>Stop server-managed"
        ));
        assert!(
            page.contains("button class=\"button\" type=\"button\" disabled>CLI worker active")
        );
    }

    #[test]
    fn escapes_untrusted_content_and_limits_links_to_source_domains() {
        let snapshot = DashboardSnapshot {
            sources: vec![SourceView {
                name: "NPR".to_owned(),
                endpoint: "https://www.npr.org/sections/news/".to_owned(),
                collection_method: "HTML".to_owned(),
                status: "degraded".to_owned(),
                last_error: Some("<script>bad source error</script>".to_owned()),
                ..SourceView::default()
            }],
            articles: vec![ArticleView {
                source: "npr".to_owned(),
                title: "<script>alert(1)</script>".to_owned(),
                url: "javascript:alert(1)".to_owned(),
                first_seen_at: "now".to_owned(),
                summary: Some("<img src=x onerror=alert(1)>".to_owned()),
                ..ArticleView::default()
            }],
            alerts: vec![AlertView {
                source: "npr".to_owned(),
                title: "Headline".to_owned(),
                url: "https://evil.example/".to_owned(),
                reason: "<script>prompt</script>".to_owned(),
                ..AlertView::default()
            }],
            ..DashboardSnapshot::default()
        };
        let page = render_dashboard(&snapshot);
        assert!(!page.contains("<script>alert(1)</script>"));
        assert!(page.contains("&lt;script&gt;"));
        assert!(page.contains("&lt;script&gt;bad source error&lt;/script&gt;"));
        assert!(!page.contains("href=\"javascript:"));
        assert!(!page.contains("href=\"https://evil.example/"));
    }

    #[test]
    fn preserves_search_filters_and_pagination() {
        let snapshot = DashboardSnapshot {
            search_query: "climate policy".to_owned(),
            source_filter: Some("bbc".to_owned()),
            sort: "urgency".to_owned(),
            page: 2,
            page_count: 4,
            total_filtered: 95,
            articles: vec![ArticleView {
                source: "bbc".to_owned(),
                title: "Climate policy report".to_owned(),
                url: "https://www.bbc.com/news/story".to_owned(),
                first_seen_at: "2026-11-27T00:00:00Z".to_owned(),
                published_at: Some("2026-11-26T23:00:00Z".to_owned()),
                snippet: Some("A bounded snippet.".to_owned()),
                has_body: true,
                sentiment: Some("neutral".to_owned()),
                summary: Some("A short summary.".to_owned()),
                topics: Some("climate, policy".to_owned()),
                alert_urgency: Some(8),
                ..ArticleView::default()
            }],
            ..DashboardSnapshot::default()
        };
        let page = render_dashboard(&snapshot);
        assert!(page.contains("value=\"climate policy\""));
        assert!(page.contains("value=\"bbc\" selected"));
        assert!(page.contains("value=\"urgency\" selected"));
        assert!(page.contains("Climate policy report"));
        assert!(page.contains("Read captured context"));
        assert!(page.contains("/api/v1/articles/0/body"));
        assert!(page.contains("Read full body"));
        assert!(
            page.contains("/?page=1&amp;q=climate%20policy&amp;source=bbc&amp;sort=urgency"),
            "pagination link should preserve current filters"
        );
    }

    #[test]
    fn sentiment_chart_displays_overall_and_per_source_counts() {
        let chart = render_sentiment_chart(
            &[
                NamedCountView {
                    label: "positive".to_owned(),
                    count: 3,
                },
                NamedCountView {
                    label: "negative".to_owned(),
                    count: 1,
                },
            ],
            &[(
                "NPR".to_owned(),
                vec![
                    NamedCountView {
                        label: "positive".to_owned(),
                        count: 2,
                    },
                    NamedCountView {
                        label: "negative".to_owned(),
                        count: 1,
                    },
                ],
            )],
        );
        assert!(chart.contains("<svg"));
        assert!(chart.contains("Overall · positive 3"));
        assert!(chart.contains("NPR"));
        assert!(chart.contains(">3</text>"));
    }

    #[test]
    fn topic_chart_renders_twenty_topics() {
        let topics = (0..20)
            .map(|index| NamedCountView {
                label: format!("topic-{index:02}"),
                count: 20 - index,
            })
            .collect::<Vec<_>>();
        let chart = render_topic_chart(&topics);
        assert!(chart.contains("topic-19"));
        assert_eq!(chart.matches("<rect x=").count(), 20);
    }

    #[test]
    fn captured_article_body_page_escapes_untrusted_text() {
        let page = render_article_body_page(&ArticleBodyView {
            article_id: 42,
            source: "npr".to_owned(),
            title: "Headline <script>alert(2)</script>".to_owned(),
            url: "https://www.npr.org/news/42".to_owned(),
            body: "<script>alert(1)</script>\nNews text".to_owned(),
        });
        assert!(page.contains("Article record #42"));
        assert!(page.contains("Headline &lt;script&gt;alert(2)&lt;/script&gt;"));
        assert!(page.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!page.contains("<script>alert(1)</script>"));
        assert!(page.contains("40,000 characters"));
        assert!(page.contains("href=\"https://www.npr.org/news/42\""));
        let unsafe_link = render_article_body_page(&ArticleBodyView {
            url: "https://evil.example/".to_owned(),
            ..ArticleBodyView::default()
        });
        assert!(!unsafe_link.contains("href=\"https://evil.example/\""));
    }

    #[test]
    fn error_view_escapes_message_and_charts_escape_labels() {
        let error = render_error_page("<svg onload=alert(1)>");
        assert!(error.contains("&lt;svg onload=alert(1)&gt;"));
        assert!(!error.contains("<svg onload=alert(1)>"));

        let chart = render_topic_chart(&[NamedCountView {
            label: "<script>".to_owned(),
            count: 2,
        }]);
        assert!(chart.contains("&lt;script&gt;"));
        assert!(!chart.contains("<script>"));
    }

    #[test]
    fn hourly_and_keyword_charts_render_values_and_empty_states() {
        let hourly = render_hourly_chart(&[
            HourlyCountView {
                hour: "2019-03-04T05:00Z".to_owned(),
                source: "npr".to_owned(),
                count: 3,
            },
            HourlyCountView {
                hour: "2026-11-27T10:00Z".to_owned(),
                source: "bbc".to_owned(),
                count: 5,
            },
        ]);
        assert!(hourly.contains("Hourly article counts by publisher"));
        assert!(hourly.contains("all stored history"));
        assert!(hourly.contains("2019-03-04 05"));
        assert!(hourly.contains("2026-11-27 10"));
        assert!(hourly.contains("NPR"));
        assert!(hourly.contains("BBC"));
        assert!(hourly.contains(">5</text>"));
        assert!(render_hourly_chart(&[]).contains("No article history"));

        let keywords = render_title_keyword_chart(&[NamedCountView {
            label: "public policy".to_owned(),
            count: 7,
        }]);
        assert!(keywords.contains("Top headline keywords"));
        assert!(keywords.contains("public policy"));
        assert!(keywords.contains(">7</text>"));
        assert!(render_title_keyword_chart(&[]).contains("No headline keywords"));
    }

    #[test]
    fn deep_dive_details_escape_untrusted_model_output() {
        let page = render_dashboard(&DashboardSnapshot {
            deep_dives: vec![DeepDiveView {
                article_id: 7,
                source: "npr".to_owned(),
                title: "Headline".to_owned(),
                url: "https://www.npr.org/news/1".to_owned(),
                summary: "<script>alert(1)</script>".to_owned(),
                sentiment: "neutral".to_owned(),
                key_entities: vec!["<img src=x onerror=alert(1)>".to_owned()],
                themes: vec!["topic & policy".to_owned()],
                bias_assessment: "<svg onload=alert(1)>".to_owned(),
                model: "test-model".to_owned(),
                created_at: "now".to_owned(),
            }],
            ..DashboardSnapshot::default()
        });
        assert!(page.contains("&lt;script&gt;"));
        assert!(page.contains("&lt;img src=x onerror=alert(1)&gt;"));
        assert!(page.contains("topic &amp; policy"));
        assert!(page.contains("&lt;svg onload=alert(1)&gt;"));
        assert!(!page.contains("<script>alert(1)</script>"));
    }

    #[test]
    fn deep_dive_action_requires_a_body_and_configured_provider() {
        let article = ArticleView {
            id: 27,
            source: "bbc".to_owned(),
            title: "Captured article".to_owned(),
            url: "https://www.bbc.com/news/articles/27".to_owned(),
            has_body: true,
            ..ArticleView::default()
        };
        let disabled = render_dashboard(&DashboardSnapshot {
            articles: vec![article.clone()],
            ai_configured: false,
            ..DashboardSnapshot::default()
        });
        assert!(disabled.contains("AI not configured"));
        assert!(!disabled.contains("name=\"article_id\" value=\"27\""));

        let enabled = render_dashboard(&DashboardSnapshot {
            articles: vec![article],
            ai_configured: true,
            ..DashboardSnapshot::default()
        });
        assert!(enabled.contains("/api/v1/articles/deep-dive"));
        assert!(enabled.contains("name=\"article_id\" value=\"27\""));
    }
}
