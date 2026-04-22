mod db;
mod routes;
mod state;

use dotenv::dotenv;
use sqlx::PgPool;
use state::AppState;
use std::{sync::Arc, time::Duration};
use tokio::time;
use warp::Filter;

const FLUSH_INTERVAL_MS: u64 = 100;

#[tokio::main]
async fn main() {
    dotenv().ok();

    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");

    let pool = PgPool::connect(&database_url)
        .await
        .expect("Failed to connect to Postgres");

    let state = AppState::new(pool);

    spawn_flush_task(Arc::clone(&state));

    let state_filter = {
        let s = Arc::clone(&state);
        warp::any().map(move || Arc::clone(&s))
    };

    // POST /click  { "count": 100, "mode": "direct"|"buffered" }
    let post_click = warp::path("click")
        .and(warp::post())
        .and(state_filter.clone())
        .and(warp::body::json())
        .and_then(|state, payload| async move {
            let reply = routes::handle_click(state, payload).await;
            Ok::<_, warp::Rejection>(reply)
        });

    // GET /clicks
    let get_clicks = warp::path("clicks")
        .and(warp::get())
        .and(state_filter)
        .and_then(|state| async move {
            let reply = routes::handle_get_total(state).await;
            Ok::<_, warp::Rejection>(reply)
        });

    let cors = warp::cors()
        .allow_any_origin()
        .allow_headers(vec!["content-type"])
        .allow_methods(vec!["GET", "POST"]);

    let routes = post_click.or(get_clicks).with(cors);

    // Run the server and wait for either it to finish or a ctrl+c signal
    let (_addr, server) = warp::serve(routes).bind_with_graceful_shutdown(
        ([0, 0, 0, 0], 8003),
        async {
            tokio::signal::ctrl_c()
                .await
                .expect("Failed to listen for ctrl+c");
            println!("Shutting down — flushing remaining clicks...");
        },
    );

    println!("Listening on http://0.0.0.0:8003");
    server.await;

    // Final flush — drain whatever is still in the active buffer
    if let Some(count) = state.swap() {
        println!("[shutdown] flushing {} remaining clicks", count);
        if let Err(e) = db::increment_clicks(&state.pool, count).await {
            println!("[shutdown] final flush failed: {}", e);
        } else {
            println!("[shutdown] done");
        }
    }
}

fn spawn_flush_task(state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut interval = time::interval(Duration::from_millis(FLUSH_INTERVAL_MS));

        loop {
            interval.tick().await;

            let count = match state.swap() {
                Some(c) => c,
                None => continue,
            };

            println!("[flusher] swapped {} clicks -> writing to DB", count);

            if let Err(e) = db::increment_clicks(&state.pool, count).await {
                println!("[flusher] write failed: {}", e);
                // fire and forget — approximations are acceptable
            }
        }
    });
}