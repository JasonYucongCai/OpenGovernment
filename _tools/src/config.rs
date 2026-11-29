use std::{env, net::SocketAddr, path::PathBuf, time::Duration};

use reqwest::{Client, redirect::Policy};

use crate::error::{MonitorError, Result};

#[derive(Clone)]
pub struct AppConfig {
    pub database_path: PathBuf,
    pub bind_address: SocketAddr,
    pub ai: Option<AiConfig>,
}

#[derive(Clone)]
pub struct AiConfig {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub max_calls_per_day: u32,
}

impl AppConfig {
    pub fn from_env() -> Result<Self> {
        let database_path = match non_empty_env("IWS_NEWS_DB") {
            Some(path) => PathBuf::from(path),
            None => default_database_path()?,
        };
        let bind_address = non_empty_env("IWS_NEWS_BIND")
            .unwrap_or_else(|| "127.0.0.1:8765".to_owned())
            .parse()
            .map_err(|error| {
                MonitorError::Validation(format!("invalid IWS_NEWS_BIND address: {error}"))
            })?;
        let ai = match non_empty_env("DEEPSEEK_API_KEY") {
            Some(api_key) => Some(AiConfig {
                api_key,
                base_url: non_empty_env("DEEPSEEK_BASE_URL")
                    .unwrap_or_else(|| "https://api.deepseek.com".to_owned())
                    .trim_end_matches('/')
                    .to_owned(),
                model: non_empty_env("DEEPSEEK_MODEL")
                    .unwrap_or_else(|| "deepseek-v4-pro".to_owned()),
                max_calls_per_day: ai_call_limit_from_env()?,
            }),
            None => None,
        };

        Ok(Self {
            database_path,
            bind_address,
            ai,
        })
    }

    pub fn set_bind_address(&mut self, bind_address: SocketAddr) {
        self.bind_address = bind_address;
    }
}

pub fn build_http_client() -> Result<Client> {
    Client::builder()
        .user_agent("IWS-News-Monitor/0.1.0")
        .redirect(Policy::none())
        .build()
        .map_err(MonitorError::Network)
}

fn non_empty_env(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.trim().is_empty())
}

fn ai_call_limit_from_env() -> Result<u32> {
    match non_empty_env("IWS_NEWS_AI_MAX_CALLS_PER_DAY") {
        Some(value) => value.parse::<u32>().map_err(|error| {
            MonitorError::Validation(format!(
                "IWS_NEWS_AI_MAX_CALLS_PER_DAY must be a non-negative integer: {error}"
            ))
        }),
        None => Ok(100),
    }
}

fn default_database_path() -> Result<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(root) = env::var_os("LOCALAPPDATA") {
            return Ok(PathBuf::from(root)
                .join("IWS")
                .join("news_monitor")
                .join("news.db"));
        }
        if let Some(root) = env::var_os("USERPROFILE") {
            return Ok(PathBuf::from(root)
                .join("AppData")
                .join("Local")
                .join("IWS")
                .join("news_monitor")
                .join("news.db"));
        }
    }

    #[cfg(not(windows))]
    {
        if let Some(root) = env::var_os("XDG_DATA_HOME") {
            return Ok(PathBuf::from(root)
                .join("iws")
                .join("news_monitor")
                .join("news.db"));
        }
        if let Some(root) = env::var_os("HOME") {
            return Ok(PathBuf::from(root)
                .join(".local")
                .join("share")
                .join("iws")
                .join("news_monitor")
                .join("news.db"));
        }
    }

    let current_dir = env::current_dir()?;
    Ok(current_dir
        .join("data")
        .join("news_monitor")
        .join("news.db"))
}

pub const NEWS_TIMEOUT: Duration = Duration::from_secs(20);
pub const BODY_TIMEOUT: Duration = Duration::from_secs(8);
pub const AI_TIMEOUT: Duration = Duration::from_secs(90);
