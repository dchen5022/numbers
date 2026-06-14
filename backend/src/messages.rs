//! WebSocket message types and the per-viewer state view.

use serde::{Deserialize, Serialize};

use crate::game::{Card, Game, Groupings, Phase, PlayerResult};

/// Messages from client to server.
#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
pub enum ClientMessage {
    /// Host starts the game.
    Start,
    /// Host resets back to the lobby.
    Reset,
    /// Submit a guess for the current turn. `rank` is required only in round 3.
    Guess { position: u8, rank: Option<u8> },
}

/// Messages from server to client.
#[derive(Debug, Serialize)]
#[serde(tag = "type")]
pub enum ServerMessage {
    State(StateView),
    Error { message: String },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuessView {
    pub round: u8,
    pub position: u8,
    pub rank: Option<u8>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    pub id: String,
    pub name: String,
    pub seat: usize,
    pub is_host: bool,
    pub connected: bool,
    /// The player's card, masked to `null` when the viewer isn't allowed to see it.
    pub card: Option<Card>,
    pub guesses: Vec<GuessView>,
    pub is_current_turn: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YouView {
    pub id: String,
    pub name: String,
    pub seat: usize,
    pub is_host: bool,
    /// Your own card; only revealed after your round-3 guess (or at reveal).
    pub card: Option<Card>,
    pub is_current_turn: bool,
}

/// A complete, viewer-specific snapshot of the game.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StateView {
    pub phase: Phase,
    pub you: YouView,
    pub players: Vec<PlayerView>,
    pub num_players: usize,
    pub min_players: usize,
    pub max_players: usize,
    pub num_positions: u8,
    pub groupings: Groupings,
    pub current_round: Option<u8>,
    pub results: Option<Vec<PlayerResult>>,
}

impl StateView {
    /// Build the snapshot as seen by `viewer_id`.
    pub fn for_viewer(game: &Game, viewer_id: &str) -> Self {
        let current_id = game
            .players
            .iter()
            .find(|p| p.seat == game.current_seat)
            .map(|p| p.id.clone());
        let in_round = game.phase.round().is_some();

        let players = game
            .players
            .iter()
            .map(|p| {
                let is_you = p.id == viewer_id;
                // You can always see others' cards; your own only when revealed.
                let card = if !is_you || game.own_card_visible(viewer_id) {
                    Some(p.card)
                } else {
                    None
                };
                PlayerView {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    seat: p.seat,
                    is_host: game.is_host(&p.id),
                    connected: p.connected,
                    card,
                    guesses: p
                        .guesses
                        .iter()
                        .map(|g| GuessView {
                            round: g.round,
                            position: g.position,
                            rank: g.rank,
                        })
                        .collect(),
                    is_current_turn: in_round && current_id.as_deref() == Some(&p.id),
                }
            })
            .collect();

        let me = game.player_by_id(viewer_id);
        let you = YouView {
            id: viewer_id.to_string(),
            name: me.map(|p| p.name.clone()).unwrap_or_default(),
            seat: me.map(|p| p.seat).unwrap_or(0),
            is_host: game.is_host(viewer_id),
            card: if game.own_card_visible(viewer_id) {
                me.map(|p| p.card)
            } else {
                None
            },
            is_current_turn: in_round && current_id.as_deref() == Some(viewer_id),
        };

        StateView {
            phase: game.phase,
            you,
            players,
            num_players: game.players.len(),
            min_players: crate::game::MIN_PLAYERS,
            max_players: crate::game::MAX_PLAYERS,
            num_positions: game.num_positions,
            groupings: game.groupings,
            current_round: game.phase.round(),
            results: game.results.clone(),
        }
    }
}
