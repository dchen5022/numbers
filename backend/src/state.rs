//! Shared application state: the single game guarded by a mutex, plus a broadcast
//! channel used to notify all connected clients that the state changed.

use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

use crate::game::Game;

#[derive(Clone)]
pub struct AppState {
    pub game: Arc<Mutex<Game>>,
    /// A tick is sent whenever the game state changes; each WS connection re-renders
    /// its own personalized view in response.
    pub tx: broadcast::Sender<()>,
}

impl AppState {
    pub fn new() -> Self {
        let (tx, _rx) = broadcast::channel(64);
        AppState {
            game: Arc::new(Mutex::new(Game::new())),
            tx,
        }
    }

    /// Notify all connections that state changed (ignore if no receivers).
    pub fn notify(&self) {
        let _ = self.tx.send(());
    }
}

impl Default for AppState {
    fn default() -> Self {
        AppState::new()
    }
}
