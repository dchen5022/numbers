//! Axum HTTP + WebSocket server for the "Numbers" card game (single room MVP).

mod game;
mod messages;
mod state;

use std::net::SocketAddr;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use futures::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::json;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};

use crate::messages::{ClientMessage, ServerMessage, StateView};
use crate::state::AppState;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let app_state = AppState::new();

    // Serve the built frontend (SPA) from STATIC_DIR. Any unknown path falls back to
    // index.html so client-side state still loads. In dev you can ignore this and use
    // the Vite dev server instead; in production point a Cloudflare Tunnel here.
    let static_dir = std::env::var("STATIC_DIR").unwrap_or_else(|_| "frontend/dist".into());
    let index_html = format!("{static_dir}/index.html");
    let serve_dir = ServeDir::new(&static_dir).fallback(ServeFile::new(index_html));

    let app = Router::new()
        .route("/api/join", post(join))
        .route("/api/state", get(get_state))
        .route("/ws", get(ws_handler))
        .fallback_service(serve_dir)
        .layer(CorsLayer::permissive())
        .with_state(app_state);

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("listening on http://{addr} (serving static from {static_dir})");
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

#[derive(Deserialize)]
struct JoinBody {
    name: String,
}

async fn join(State(app): State<AppState>, Json(body): Json<JoinBody>) -> impl IntoResponse {
    let name = body.name.trim().to_string();
    if name.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Name required" })),
        )
            .into_response();
    }
    let result = {
        let mut game = app.game.lock().unwrap();
        game.join(name)
    };
    match result {
        Ok(token) => {
            app.notify();
            (StatusCode::OK, Json(json!({ "token": token }))).into_response()
        }
        Err(e) => (StatusCode::CONFLICT, Json(json!({ "error": e }))).into_response(),
    }
}

#[derive(Deserialize)]
struct TokenQuery {
    token: String,
}

async fn get_state(State(app): State<AppState>, Query(q): Query<TokenQuery>) -> impl IntoResponse {
    let game = app.game.lock().unwrap();
    if game.player_by_id(&q.token).is_none() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Unknown token" })),
        )
            .into_response();
    }
    let view = StateView::for_viewer(&game, &q.token);
    (StatusCode::OK, Json(view)).into_response()
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    Query(q): Query<TokenQuery>,
    State(app): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, app, q.token))
}

async fn handle_socket(socket: WebSocket, app: AppState, token: String) {
    // Verify the token corresponds to a known player; mark connected.
    {
        let mut game = app.game.lock().unwrap();
        match game.players.iter_mut().find(|p| p.id == token) {
            Some(p) => p.connected = true,
            None => return, // unknown token: drop the connection
        }
    }
    app.notify();

    let (mut sender, mut receiver) = socket.split();
    let mut rx = app.tx.subscribe();

    // Send the initial state immediately.
    send_state(&mut sender, &app, &token).await;

    loop {
        tokio::select! {
            // State changed somewhere: push this viewer's fresh snapshot.
            tick = rx.recv() => {
                // On lag, the next successful recv re-syncs the full state.
                if tick.is_ok() {
                    send_state(&mut sender, &app, &token).await;
                }
            }
            // Inbound message from this client.
            msg = receiver.next() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        handle_client_message(&app, &token, &text, &mut sender).await;
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {} // ignore binary/ping/pong
                    Some(Err(_)) => break,
                }
            }
        }
    }

    // Mark disconnected on exit.
    {
        let mut game = app.game.lock().unwrap();
        if let Some(p) = game.players.iter_mut().find(|p| p.id == token) {
            p.connected = false;
        }
    }
    app.notify();
}

async fn handle_client_message(
    app: &AppState,
    token: &str,
    text: &str,
    sender: &mut futures::stream::SplitSink<WebSocket, Message>,
) {
    let parsed: Result<ClientMessage, _> = serde_json::from_str(text);
    let action_result = match parsed {
        Ok(ClientMessage::Start) => {
            let mut game = app.game.lock().unwrap();
            game.start(token)
        }
        Ok(ClientMessage::Reset) => {
            let mut game = app.game.lock().unwrap();
            if game.is_host(token) {
                game.reset();
                Ok(())
            } else {
                Err("Only the host can reset the game".to_string())
            }
        }
        Ok(ClientMessage::Guess { position, rank }) => {
            let mut game = app.game.lock().unwrap();
            game.submit_guess(token, position, rank)
        }
        Err(_) => Err("Invalid message".to_string()),
    };

    match action_result {
        Ok(()) => app.notify(),
        Err(message) => {
            let msg = ServerMessage::Error { message };
            let _ = sender
                .send(Message::Text(serde_json::to_string(&msg).unwrap().into()))
                .await;
        }
    }
}

async fn send_state(
    sender: &mut futures::stream::SplitSink<WebSocket, Message>,
    app: &AppState,
    token: &str,
) {
    let view = {
        let game = app.game.lock().unwrap();
        StateView::for_viewer(&game, token)
    };
    let msg = ServerMessage::State(view);
    let _ = sender
        .send(Message::Text(serde_json::to_string(&msg).unwrap().into()))
        .await;
}
