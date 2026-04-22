use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde::{Deserialize, Serialize};

use crate::db;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct ClickPayload {
    pub count: Option<u64>,
    pub mode: Option<String>,
}

#[derive(Serialize)]
pub struct ClickResponse {
    pub mode: String,
    pub accepted: u64,
    pub message: String,
}

#[derive(Serialize)]
pub struct TotalResponse {
    pub total: i64,
}

pub async fn handle_click(
    state: Arc<AppState>,
    payload: ClickPayload,
) -> impl warp::Reply {
    let count = payload.count.unwrap_or(1);
    let mode = payload.mode.as_deref().unwrap_or("direct").to_string();

    let response = match mode.as_str() {
        "buffered" => handle_buffered(state, count).await,
        _ => handle_direct(state, count).await,
    };

    warp::reply::json(&response)
}

async fn handle_direct(state: Arc<AppState>, count: u64) -> ClickResponse {
    match db::increment_clicks(&state.pool, count).await {
        Ok(_) => ClickResponse {
            mode: "direct".into(),
            accepted: count,
            message: format!("Wrote {} click(s) directly to DB", count),
        },
        Err(e) => ClickResponse {
            mode: "direct".into(),
            accepted: 0,
            message: format!("DB write failed: {}", e),
        },
    }
}

async fn handle_buffered(state: Arc<AppState>, count: u64) -> ClickResponse {
    state.active.fetch_add(count, Ordering::Relaxed);

    ClickResponse {
        mode: "buffered".into(),
        accepted: count,
        message: format!("Buffered {} click(s) — flushed to DB every 100ms", count),
    }
}

/// GET /clicks — just read what's confirmed in the DB, no in-flight tracking.
/// Approximation is fine here; we're not billing anyone.
pub async fn handle_get_total(state: Arc<AppState>) -> impl warp::Reply {
    match db::get_total(&state.pool).await {
        Ok(total) => warp::reply::json(&TotalResponse { total }),
        Err(e) => warp::reply::json(&TotalResponse { total: -1 }),
    }
}