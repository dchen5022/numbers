//! Axum HTTP + WebSocket server for the "Numbers" card game. Supports multiple
//! concurrent rooms, each an independent game keyed by a short room code.

mod game;
mod messages;
mod state;

use std::net::SocketAddr;
use std::time::Duration;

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
use tokio::sync::broadcast::error::RecvError;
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

    // Background task: periodically reap rooms that have been empty past their TTL so
    // abandoned games don't leak memory.
    {
        let app_state = app_state.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(60));
            loop {
                interval.tick().await;
                app_state.sweep_idle_rooms();
            }
        });
    }

    // Serve the built frontend (SPA) from STATIC_DIR. Any unknown path falls back to
    // index.html so client-side routes (e.g. /r/ABCD) still load. In dev you can ignore
    // this and use the Vite dev server instead; in production point a Cloudflare Tunnel
    // here.
    let static_dir = std::env::var("STATIC_DIR").unwrap_or_else(|_| "frontend/dist".into());
    let index_html = format!("{static_dir}/index.html");
    let serve_dir = ServeDir::new(&static_dir).fallback(ServeFile::new(index_html));

    let app = Router::new()
        .route("/api/rooms", post(create_room))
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

/// Create a new empty room; the caller then joins it via `/api/join`.
async fn create_room(State(app): State<AppState>) -> impl IntoResponse {
    let code = app.create_room();
    (StatusCode::OK, Json(json!({ "room": code })))
}

#[derive(Deserialize)]
struct JoinBody {
    name: String,
    room: String,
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
    // `None` => room doesn't exist; `Some(result)` => join attempt outcome.
    let outcome = {
        let mut rooms = app.rooms.lock().unwrap();
        rooms.get_mut(&body.room).map(|r| r.game.join(name))
    };
    match outcome {
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Room not found" })),
        )
            .into_response(),
        Some(Ok(token)) => {
            app.notify(&body.room);
            (StatusCode::OK, Json(json!({ "token": token }))).into_response()
        }
        Some(Err(e)) => (StatusCode::CONFLICT, Json(json!({ "error": e }))).into_response(),
    }
}

#[derive(Deserialize)]
struct RoomTokenQuery {
    room: String,
    token: String,
}

async fn get_state(
    State(app): State<AppState>,
    Query(q): Query<RoomTokenQuery>,
) -> impl IntoResponse {
    let rooms = app.rooms.lock().unwrap();
    let Some(r) = rooms.get(&q.room) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Room not found" })),
        )
            .into_response();
    };
    if r.game.player_by_id(&q.token).is_none() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Unknown token" })),
        )
            .into_response();
    }
    let view = StateView::for_viewer(&r.game, &q.token);
    (StatusCode::OK, Json(view)).into_response()
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    Query(q): Query<RoomTokenQuery>,
    State(app): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, app, q.room, q.token))
}

async fn handle_socket(socket: WebSocket, app: AppState, room: String, token: String) {
    // Verify the token corresponds to a known player in this room; mark connected.
    if !app.mark_connected(&room, &token) {
        return; // unknown room or token: drop the connection
    }
    app.notify(&room);

    let (mut sender, mut receiver) = socket.split();
    let Some(mut rx) = app.subscribe(&room) else {
        return; // room vanished between connect and subscribe
    };

    // Send the initial state immediately.
    send_state(&mut sender, &app, &room, &token).await;

    loop {
        tokio::select! {
            // State changed somewhere in this room: push this viewer's fresh snapshot.
            tick = rx.recv() => {
                match tick {
                    // On lag, a fresh snapshot re-syncs the full state anyway.
                    Ok(()) | Err(RecvError::Lagged(_)) => {
                        send_state(&mut sender, &app, &room, &token).await;
                    }
                    // Room was reaped: nothing left to listen to.
                    Err(RecvError::Closed) => break,
                }
            }
            // Inbound message from this client.
            msg = receiver.next() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        handle_client_message(&app, &room, &token, &text, &mut sender).await;
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {} // ignore binary/ping/pong
                    Some(Err(_)) => break,
                }
            }
        }
    }

    // Mark disconnected on exit.
    app.mark_disconnected(&room, &token);
    app.notify(&room);
}

async fn handle_client_message(
    app: &AppState,
    room: &str,
    token: &str,
    text: &str,
    sender: &mut futures::stream::SplitSink<WebSocket, Message>,
) {
    let parsed: Result<ClientMessage, _> = serde_json::from_str(text);
    let action_result = {
        let mut rooms = app.rooms.lock().unwrap();
        let game = match rooms.get_mut(room) {
            Some(r) => &mut r.game,
            None => return, // room gone; the recv loop will exit shortly
        };
        match parsed {
            Ok(ClientMessage::Start) => game.start(token),
            Ok(ClientMessage::Reset) => {
                if game.is_host(token) {
                    game.reset();
                    Ok(())
                } else {
                    Err("Only the host can reset the game".to_string())
                }
            }
            Ok(ClientMessage::Guess { position, rank }) => game.submit_guess(token, position, rank),
            Err(_) => Err("Invalid message".to_string()),
        }
    };

    match action_result {
        Ok(()) => app.notify(room),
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
    room: &str,
    token: &str,
) {
    let view = {
        let rooms = app.rooms.lock().unwrap();
        match rooms.get(room) {
            Some(r) => StateView::for_viewer(&r.game, token),
            None => return, // room reaped: skip; the recv loop will exit
        }
    };
    let msg = ServerMessage::State(view);
    let _ = sender
        .send(Message::Text(serde_json::to_string(&msg).unwrap().into()))
        .await;
}
