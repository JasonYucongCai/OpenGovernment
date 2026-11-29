use serde_json::Value;
use uuid::Uuid;

use crate::{app::AppState, error::MonitorError, models::Command, object};

pub struct ExecutionOutput {
    pub invocation_id: String,
    pub operation: String,
    pub result: Value,
}

pub struct ExecutionFailure {
    pub invocation_id: String,
    pub operation: String,
    pub error: MonitorError,
}

pub async fn execute(
    state: &AppState,
    command: Command,
) -> std::result::Result<ExecutionOutput, ExecutionFailure> {
    let invocation_id = Uuid::new_v4().to_string();
    let operation = command.operation.to_string();

    if let Err(error) = command.validate() {
        state
            .record_activity(
                "WARN",
                format!("IPP invocation {invocation_id} rejected: {error}"),
            )
            .await;
        return Err(ExecutionFailure {
            invocation_id,
            operation,
            error,
        });
    }

    state
        .record_activity(
            "INFO",
            format!("IPP invocation {invocation_id} admitted: {operation}"),
        )
        .await;

    match object::invoke(state, &command).await {
        Ok(result) => {
            state
                .record_activity(
                    "INFO",
                    format!("IPP invocation {invocation_id} completed: {operation}"),
                )
                .await;
            Ok(ExecutionOutput {
                invocation_id,
                operation,
                result,
            })
        }
        Err(error) => {
            state
                .record_activity(
                    "ERROR",
                    format!("IPP invocation {invocation_id} failed: {error}"),
                )
                .await;
            Err(ExecutionFailure {
                invocation_id,
                operation,
                error,
            })
        }
    }
}
