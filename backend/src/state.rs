//! Shared application state: a registry of rooms, each holding its own game guarded
//! by the outer mutex plus a per-room broadcast channel used to notify that room's
//! connected clients that the state changed.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rand::RngExt;
use tokio::sync::broadcast;

use crate::game::Game;

/// Room codes are drawn from an unambiguous alphabet (no 0/O, 1/I).
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CODE_LEN: usize = 4;
/// A room with no connected players for longer than this is reaped. Generous so a
/// brief disconnect (refresh, network blip) still finds its game on reconnect.
const ROOM_TTL: Duration = Duration::from_secs(30 * 60);

/// A single game plus the broadcast channel its clients listen on.
pub struct Room {
    pub game: Game,
    /// A tick is sent whenever this room's state changes; each WS connection in the
    /// room re-renders its own personalized view in response.
    pub tx: broadcast::Sender<()>,
    /// When the room last had zero connected players (set at creation). `None` while
    /// at least one player is connected. Used by the idle sweep.
    pub empty_since: Option<Instant>,
}

#[derive(Clone)]
pub struct AppState {
    pub rooms: Arc<Mutex<HashMap<String, Room>>>,
}

impl AppState {
    pub fn new() -> Self {
        AppState {
            rooms: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Create a fresh, empty room and return its (unique) code.
    pub fn create_room(&self) -> String {
        let mut rooms = self.rooms.lock().unwrap();
        let code = loop {
            let candidate = random_code();
            if !rooms.contains_key(&candidate) {
                break candidate;
            }
        };
        let (tx, _rx) = broadcast::channel(64);
        rooms.insert(
            code.clone(),
            Room {
                game: Game::new(),
                tx,
                empty_since: Some(Instant::now()),
            },
        );
        code
    }

    /// Notify all connections in `room` that its state changed (no-op if gone).
    pub fn notify(&self, room: &str) {
        let rooms = self.rooms.lock().unwrap();
        if let Some(r) = rooms.get(room) {
            let _ = r.tx.send(());
        }
    }

    /// Subscribe to a room's change ticks, if the room exists.
    pub fn subscribe(&self, room: &str) -> Option<broadcast::Receiver<()>> {
        let rooms = self.rooms.lock().unwrap();
        rooms.get(room).map(|r| r.tx.subscribe())
    }

    /// Mark a player connected. Returns false if the room or token is unknown so the
    /// caller can drop the connection.
    pub fn mark_connected(&self, room: &str, token: &str) -> bool {
        let mut rooms = self.rooms.lock().unwrap();
        let Some(r) = rooms.get_mut(room) else {
            return false;
        };
        let Some(p) = r.game.players.iter_mut().find(|p| p.id == token) else {
            return false;
        };
        p.connected = true;
        r.empty_since = None;
        true
    }

    /// Mark a player disconnected; if the room is now empty, start its idle timer.
    pub fn mark_disconnected(&self, room: &str, token: &str) {
        let mut rooms = self.rooms.lock().unwrap();
        if let Some(r) = rooms.get_mut(room) {
            if let Some(p) = r.game.players.iter_mut().find(|p| p.id == token) {
                p.connected = false;
            }
            if !r.game.players.iter().any(|p| p.connected) {
                r.empty_since = Some(Instant::now());
            }
        }
    }

    /// Remove rooms that have had no connected players for longer than `ROOM_TTL`.
    pub fn sweep_idle_rooms(&self) {
        let mut rooms = self.rooms.lock().unwrap();
        rooms.retain(|_, r| match r.empty_since {
            Some(since) => since.elapsed() < ROOM_TTL,
            None => true,
        });
    }
}

impl Default for AppState {
    fn default() -> Self {
        AppState::new()
    }
}

fn random_code() -> String {
    let mut rng = rand::rng();
    (0..CODE_LEN)
        .map(|_| CODE_ALPHABET[rng.random_range(0..CODE_ALPHABET.len())] as char)
        .collect()
}
