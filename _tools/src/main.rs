use std::net::SocketAddr;

use clap::{Parser, Subcommand};
use iws_news_monitor::{
    AppConfig, AppState, Database, Result,
    config::build_http_client,
    executor,
    models::{Command, CommandData, NewsSource, Operation},
    server,
};
use serde_json::to_string_pretty;

#[derive(Debug, Parser)]
#[command(
    name = "iws-news-monitor",
    version,
    about = "IWS news monitoring arsenal"
)]
#[command(subcommand_required = false)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Serve {
        #[arg(long)]
        bind: Option<SocketAddr>,
    },
    Fetch {
        #[arg(long)]
        once: bool,
        #[arg(long, default_value_t = 60)]
        interval: u64,
    },
    Analyze {
        #[arg(long)]
        once: bool,
        #[arg(long, default_value_t = 30)]
        interval: u64,
        #[arg(long, default_value_t = 5)]
        batch: u32,
        #[arg(long, value_parser = ["npr", "bbc", "cnn"])]
        source: Option<String>,
        #[arg(long)]
        full: bool,
        #[arg(long)]
        dry_run: bool,
    },
    Alerts {
        #[arg(long)]
        once: bool,
        #[arg(long, default_value_t = 10)]
        interval: u64,
        #[arg(long, default_value_t = 3)]
        batch: u32,
    },
    Agent {
        #[arg(long)]
        once: bool,
        #[arg(long, default_value_t = 30)]
        interval: u64,
        #[arg(long, default_value_t = 5)]
        analysis_batch: u32,
        #[arg(long, default_value_t = 3)]
        alert_batch: u32,
    },
    DeepDive {
        #[arg(long)]
        article_id: Option<i64>,
    },
    Stats,
    Sources,
}

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("news monitor failed: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let cli = Cli::parse();
    let mut config = AppConfig::from_env()?;
    if let Some(Commands::Serve {
        bind: Some(address),
    }) = &cli.command
    {
        config.set_bind_address(*address);
    }

    let database = Database::new(config.database_path.clone());
    database.initialize().await?;
    let client = build_http_client()?;
    let state = if matches!(&cli.command, None | Some(Commands::Serve { .. })) {
        AppState::new(config, database, client)
    } else {
        AppState::new_cli(config, database, client)
    };

    match cli.command.unwrap_or(Commands::Serve { bind: None }) {
        Commands::Serve { .. } => server::serve(state).await?,
        Commands::Fetch { once: true, .. } => {
            let output = executor::execute(
                &state,
                Command {
                    operation: Operation::FetchOnce,
                    data: CommandData::default(),
                },
            )
            .await
            .map_err(|failure| failure.error)?;
            println!("{}", to_string_pretty(&output.result)?);
        }
        Commands::Fetch {
            once: false,
            interval,
        } => {
            if !(5..=86_400).contains(&interval) {
                return Err(iws_news_monitor::MonitorError::Validation(
                    "fetch interval must be between 5 and 86400 seconds".to_owned(),
                ));
            }
            state.run_fetch_loop(interval).await?;
        }
        Commands::Analyze {
            once,
            interval,
            batch,
            source,
            full,
            dry_run,
        } => {
            let source = source
                .as_deref()
                .map(|value| {
                    NewsSource::from_id(value).ok_or_else(|| {
                        iws_news_monitor::MonitorError::Validation(
                            "source must be npr, bbc, or cnn".to_owned(),
                        )
                    })
                })
                .transpose()?;
            if dry_run {
                let preview = state.preview_analysis(batch, source, full).await?;
                println!("{}", to_string_pretty(&preview)?);
            } else if once {
                let output = executor::execute(
                    &state,
                    Command {
                        operation: Operation::SentimentAnalyze,
                        data: CommandData {
                            limit: Some(batch),
                            source,
                            use_body: Some(full),
                            ..CommandData::default()
                        },
                    },
                )
                .await
                .map_err(|failure| failure.error)?;
                println!("{}", to_string_pretty(&output.result)?);
            } else {
                if source.is_some() || full {
                    return Err(iws_news_monitor::MonitorError::Validation(
                        "--source and --full apply only with --once or --dry-run".to_owned(),
                    ));
                }
                state.run_sentiment_loop(interval, batch).await?;
            }
        }
        Commands::DeepDive { article_id } => {
            let output = executor::execute(
                &state,
                Command {
                    operation: Operation::DeepDiveRun,
                    data: CommandData {
                        article_id,
                        ..CommandData::default()
                    },
                },
            )
            .await
            .map_err(|failure| failure.error)?;
            println!("{}", to_string_pretty(&output.result)?);
        }
        Commands::Alerts {
            once: true, batch, ..
        } => {
            let output = executor::execute(
                &state,
                Command {
                    operation: Operation::AlertsCheck,
                    data: CommandData {
                        alert_batch: Some(batch),
                        ..CommandData::default()
                    },
                },
            )
            .await
            .map_err(|failure| failure.error)?;
            println!("{}", to_string_pretty(&output.result)?);
        }
        Commands::Alerts {
            once: false,
            interval,
            batch,
        } => {
            state.run_alert_loop(interval, batch).await?;
        }
        Commands::Agent {
            once: true,
            analysis_batch,
            alert_batch,
            ..
        } => {
            let output = executor::execute(
                &state,
                Command {
                    operation: Operation::AgentRunOnce,
                    data: CommandData {
                        limit: Some(analysis_batch),
                        alert_batch: Some(alert_batch),
                        ..CommandData::default()
                    },
                },
            )
            .await
            .map_err(|failure| failure.error)?;
            println!("{}", to_string_pretty(&output.result)?);
        }
        Commands::Agent {
            once: false,
            interval,
            analysis_batch,
            alert_batch,
        } => {
            state
                .run_agent_loop(interval, analysis_batch, alert_batch)
                .await?;
        }
        Commands::Stats => {
            let output = executor::execute(
                &state,
                Command {
                    operation: Operation::Status,
                    data: CommandData::default(),
                },
            )
            .await
            .map_err(|failure| failure.error)?;
            println!("{}", to_string_pretty(&output.result)?);
        }
        Commands::Sources => {
            let output = executor::execute(
                &state,
                Command {
                    operation: Operation::SourcesList,
                    data: CommandData::default(),
                },
            )
            .await
            .map_err(|failure| failure.error)?;
            println!("{}", to_string_pretty(&output.result)?);
        }
    }

    Ok(())
}
