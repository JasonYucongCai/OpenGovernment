use thiserror::Error;

pub type Result<T> = std::result::Result<T, MonitorError>;

#[derive(Debug, Error)]
pub enum MonitorError {
    #[error("invalid request: {0}")]
    Validation(String),
    #[error("database operation failed: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("network request failed: {0}")]
    Network(#[from] reqwest::Error),
    #[error("invalid URL: {0}")]
    Url(#[from] url::ParseError),
    #[error("I/O operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON encoding or decoding failed: {0}")]
    Json(#[from] serde_json::Error),
    #[error("RSS document could not be parsed: {0}")]
    Rss(String),
    #[error("background task failed: {0}")]
    Task(String),
    #[error("news source returned HTTP status {0}")]
    HttpStatus(u16),
    #[error("AI provider returned HTTP status {0}")]
    ProviderStatus(u16),
    #[error("AI provider response was invalid: {0}")]
    ProviderResponse(String),
    #[error("AI analysis is unavailable; configure DEEPSEEK_API_KEY")]
    AiNotConfigured,
    #[error("daily AI call budget exhausted ({0} calls per UTC day)")]
    AiBudgetExceeded(u32),
    #[error("a news polling cycle is already running")]
    PollBusy,
    #[error("a sentiment analysis request is already running")]
    AnalysisBusy,
    #[error("an urgency analysis request is already running")]
    AlertsBusy,
    #[error("an agent cycle is already running")]
    AgentBusy,
    #[error("a {0} worker is already active in another process; stop it there first")]
    WorkerAlreadyRunning(String),
    #[error("a deep-dive analysis is already running")]
    DeepDiveBusy,
    #[error("article {0} was not found")]
    ArticleNotFound(i64),
    #[error("article {0} is not pending with a captured body for deep-dive analysis")]
    DeepDiveArticleUnavailable(i64),
    #[error("no pending article with a captured body is available for deep-dive analysis")]
    NoPendingDeepDiveArticle,
    #[error("article URL is not allowed for source {0}")]
    UnsafeArticleUrl(String),
    #[error("news source exceeded the redirect limit")]
    TooManyRedirects,
    #[error("HTTP response exceeded the configured size limit")]
    ResponseTooLarge,
}
