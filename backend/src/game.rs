//! Core game state and rules for "Numbers".
//!
//! Rules summary:
//! - 4..=8 players, each dealt one card from a standard 52-card deck.
//! - A player cannot see their own card but can see everyone else's.
//! - Players guess their *position*: rank order where position 1 = highest card.
//!   Tied ranks share a position.
//! - Rounds 1 & 2: guess position only. Round 3: guess position + rank; the player's
//!   own card is revealed to them right after their final guess.
//! - At reveal, each player's final guess is checked for position and rank separately.

use rand::seq::SliceRandom;
use rand::RngExt;
use serde::Serialize;
use std::collections::BTreeSet;

pub const MIN_PLAYERS: usize = 4;
pub const MAX_PLAYERS: usize = 8;
pub const MAX_RANK: u8 = 13;
pub const MIN_RANK: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Suit {
    Clubs,
    Diamonds,
    Hearts,
    Spades,
}

impl Suit {
    fn all() -> [Suit; 4] {
        [Suit::Clubs, Suit::Diamonds, Suit::Hearts, Suit::Spades]
    }
}

/// A playing card. `rank` is 1..=13 where 1=A, 11=J, 12=Q, 13=K. Suit is cosmetic
/// (only present so 4-of-a-kind etc. are possible); ranking ignores suit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Card {
    pub rank: u8,
    pub suit: Suit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Lobby,
    Round1,
    Round2,
    Round3,
    Reveal,
}

impl Phase {
    /// The round number (1, 2, 3) for a playing phase, else None.
    pub fn round(self) -> Option<u8> {
        match self {
            Phase::Round1 => Some(1),
            Phase::Round2 => Some(2),
            Phase::Round3 => Some(3),
            Phase::Lobby | Phase::Reveal => None,
        }
    }

    fn next(self) -> Phase {
        match self {
            Phase::Round1 => Phase::Round2,
            Phase::Round2 => Phase::Round3,
            Phase::Round3 => Phase::Reveal,
            other => other,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Guess {
    pub round: u8,
    pub position: u8,
    /// Only set in round 3.
    pub rank: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub id: String,
    pub name: String,
    pub seat: usize,
    pub card: Card,
    pub guesses: Vec<Guess>,
    pub connected: bool,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Groupings {
    pub four: usize,
    pub three: usize,
    pub pair: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerResult {
    pub player_id: String,
    pub actual_rank: u8,
    pub actual_position: u8,
    pub guessed_position: Option<u8>,
    pub guessed_rank: Option<u8>,
    pub position_correct: bool,
    pub rank_correct: bool,
}

pub struct Game {
    pub phase: Phase,
    pub players: Vec<Player>,
    // Only None when Game is being initialized
    pub host_id: Option<String>,
    pub num_positions: u8,
    pub groupings: Groupings,
    /// Seat whose turn it currently is (meaningful only in round phases).
    pub current_seat: usize,
    pub results: Option<Vec<PlayerResult>>,
}

impl Game {
    pub fn new() -> Self {
        Game {
            phase: Phase::Lobby,
            players: Vec::new(),
            host_id: None,
            num_positions: 0,
            groupings: Groupings::default(),
            current_seat: 0,
            results: None,
        }
    }

    /// Return to the lobby for a new game, keeping the current roster (and host) so
    /// players don't have to rejoin. Clears cards, guesses, and results.
    pub fn reset(&mut self) {
        self.phase = Phase::Lobby;
        self.num_positions = 0;
        self.groupings = Groupings::default();
        self.current_seat = 0;
        self.results = None;
        for p in self.players.iter_mut() {
            p.guesses.clear();
            p.card = Card {
                rank: 0,
                suit: Suit::Clubs,
            };
        }
    }

    pub fn player_by_id(&self, id: &str) -> Option<&Player> {
        self.players.iter().find(|p| p.id == id)
    }

    pub fn is_host(&self, id: &str) -> bool {
        self.host_id.as_deref() == Some(id)
    }

    /// Add a player in the lobby. Returns the new player's id (token).
    pub fn join(&mut self, name: String) -> Result<String, String> {
        if self.phase != Phase::Lobby {
            return Err("Game already in progress".into());
        }
        if self.players.len() >= MAX_PLAYERS {
            return Err("Game is full".into());
        }
        let id = uuid::Uuid::new_v4().to_string();
        let seat = self.players.len();
        // Card is dealt at start_game; placeholder until then.
        let placeholder = Card {
            rank: 0,
            suit: Suit::Clubs,
        };
        self.players.push(Player {
            id: id.clone(),
            name,
            seat,
            card: placeholder,
            guesses: Vec::new(),
            connected: true,
        });
        if self.host_id.is_none() {
            self.host_id = Some(id.clone());
        }
        Ok(id)
    }

    /// Host starts the game: deal cards, compute groupings/positions, pick a random
    /// starting seat, advance to Round1.
    pub fn start(&mut self, requester: &str) -> Result<(), String> {
        if self.phase != Phase::Lobby {
            return Err("Game already started".into());
        }
        if !self.is_host(requester) {
            return Err("Only the host can start the game".into());
        }
        let n = self.players.len();
        if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&n) {
            return Err(format!("Need {MIN_PLAYERS}-{MAX_PLAYERS} players to start"));
        }

        let cards = deal(n);
        for (player, card) in self.players.iter_mut().zip(cards.iter()) {
            player.card = *card;
            player.guesses.clear();
        }
        self.groupings = groupings(&cards);
        self.num_positions = num_positions(&cards) as u8;
        self.current_seat = rand::rng().random_range(0..n);
        self.phase = Phase::Round1;
        self.results = None;
        Ok(())
    }

    /// Submit the current player's guess. `rank` must be Some iff in Round3.
    pub fn submit_guess(
        &mut self,
        player_id: &str,
        position: u8,
        rank: Option<u8>,
    ) -> Result<(), String> {
        let round = self
            .phase
            .round()
            .ok_or_else(|| "Not in a guessing round".to_string())?;

        let current_id = self
            .players
            .iter()
            .find(|p| p.seat == self.current_seat)
            .map(|p| p.id.clone())
            .ok_or_else(|| "No current player".to_string())?;
        if current_id != player_id {
            return Err("It's not your turn".into());
        }

        if position < 1 || position > self.num_positions {
            return Err(format!(
                "Position must be between 1 and {}",
                self.num_positions
            ));
        }

        if self.phase == Phase::Round3 {
            match rank {
                Some(r) if (1..=MAX_RANK).contains(&r) => {}
                Some(_) => {
                    return Err(format!("Rank must be between {MIN_RANK} and {MAX_RANK}").into())
                }
                None => return Err("Round 3 requires a rank guess".into()),
            }
        }
        let stored_rank = if self.phase == Phase::Round3 {
            rank
        } else {
            None
        };

        let player = self
            .players
            .iter_mut()
            .find(|p| p.id == player_id)
            .ok_or_else(|| "Player not found".to_string())?;
        player.guesses.push(Guess {
            round,
            position,
            rank: stored_rank,
        });

        self.advance_turn();
        Ok(())
    }

    /// Advance to the next seat; when a full lap completes, advance the phase.
    fn advance_turn(&mut self) {
        let n = self.players.len();
        let next = (self.current_seat + 1) % n;
        self.current_seat = next;
        // A lap completes when we wrap back to seat 0's position in turn order. We
        // detect it by checking whether every player has now made a guess for the
        // current round.
        let round = match self.phase.round() {
            Some(r) => r,
            None => return,
        };
        let everyone_guessed = self
            .players
            .iter()
            .all(|p| p.guesses.iter().any(|g| g.round == round));
        if everyone_guessed {
            self.phase = self.phase.next();
            if self.phase == Phase::Reveal {
                self.compute_results();
            }
        }
    }

    fn compute_results(&mut self) {
        let all_ranks: Vec<u8> = self.players.iter().map(|p| p.card.rank).collect();
        let results = self
            .players
            .iter()
            .map(|p| {
                let actual_position = actual_position(p.card.rank, &all_ranks);
                let final_guess = p.guesses.iter().find(|g| g.round == 3);
                let guessed_position = final_guess.map(|g| g.position);
                let guessed_rank = final_guess.and_then(|g| g.rank);
                PlayerResult {
                    player_id: p.id.clone(),
                    actual_rank: p.card.rank,
                    actual_position,
                    guessed_position,
                    guessed_rank,
                    position_correct: guessed_position == Some(actual_position),
                    rank_correct: guessed_rank == Some(p.card.rank),
                }
            })
            .collect();
        self.results = Some(results);
    }

    /// Whether `player_id` may currently see their own card.
    pub fn own_card_visible(&self, player_id: &str) -> bool {
        if self.phase == Phase::Reveal {
            return true;
        }
        // Revealed once the player has made their round-3 guess.
        self.player_by_id(player_id)
            .map(|p| p.guesses.iter().any(|g| g.round == 3))
            .unwrap_or(false)
    }
}

impl Default for Game {
    fn default() -> Self {
        Game::new()
    }
}

// ---- Pure helper functions (unit-tested) ----

/// Shuffle a full 52-card deck and deal `n` cards.
pub fn deal(n: usize) -> Vec<Card> {
    let mut deck: Vec<Card> = Vec::with_capacity(52);
    for rank in MIN_RANK..=MAX_RANK {
        for suit in Suit::all() {
            deck.push(Card { rank, suit });
        }
    }
    deck.shuffle(&mut rand::rng());
    deck.truncate(n);
    deck
}

/// Count groups of exactly 4, exactly 3, and exactly 2 of a kind among `cards`.
pub fn groupings(cards: &[Card]) -> Groupings {
    let mut counts = [0usize; MAX_RANK as usize + 1]; // index by rank 1..=13
    for c in cards {
        counts[c.rank as usize] += 1;
    }
    let mut g = Groupings::default();
    for &count in counts.iter() {
        match count {
            4 => g.four += 1,
            3 => g.three += 1,
            2 => g.pair += 1,
            _ => {}
        }
    }
    g
}

/// Number of positions = number of distinct ranks among the dealt cards.
pub fn num_positions(cards: &[Card]) -> usize {
    cards.iter().map(|c| c.rank).collect::<BTreeSet<_>>().len()
}

/// A card's actual position: 1 + number of distinct ranks strictly greater than it.
/// (Position 1 = highest; tied ranks share a position.)
pub fn actual_position(rank: u8, all_ranks: &[u8]) -> u8 {
    let greater = all_ranks
        .iter()
        .copied()
        .filter(|&r| r > rank)
        .collect::<BTreeSet<_>>()
        .len();
    (greater + 1) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(rank: u8) -> Card {
        Card {
            rank,
            suit: Suit::Spades,
        }
    }

    #[test]
    fn num_positions_with_one_four_of_a_kind() {
        // 8 players, one rank appears 4 times, the rest distinct -> 5 positions.
        let cards = vec![
            card(10),
            card(10),
            card(10),
            card(10),
            card(2),
            card(5),
            card(7),
            card(9),
        ];
        assert_eq!(num_positions(&cards), 5);
    }

    #[test]
    fn groupings_counts() {
        let cards = vec![
            card(10),
            card(10),
            card(10),
            card(10), // four of a kind
            card(5),
            card(5),
            card(5), // three of a kind
            card(7),
            card(7), // a pair
        ];
        let g = groupings(&cards);
        assert_eq!(g.four, 1);
        assert_eq!(g.three, 1);
        assert_eq!(g.pair, 1);
    }

    #[test]
    fn actual_position_with_ties() {
        // ranks: 13, 13, 10, 2 -> distinct desc: 13,10,2
        let all = vec![13u8, 13, 10, 2];
        assert_eq!(actual_position(13, &all), 1); // both 13s share position 1
        assert_eq!(actual_position(10, &all), 2);
        assert_eq!(actual_position(2, &all), 3);
    }

    #[test]
    fn deal_is_unique_and_sized() {
        let cards = deal(8);
        assert_eq!(cards.len(), 8);
        let distinct: BTreeSet<(u8, &str)> = cards
            .iter()
            .map(|c| (c.rank, format!("{:?}", c.suit).leak() as &str))
            .collect();
        assert_eq!(distinct.len(), 8, "dealt cards must be distinct");
    }

    #[test]
    fn full_game_flow_advances_phases_and_reveals() {
        let mut game = Game::new();
        let mut ids = Vec::new();
        for i in 0..4 {
            ids.push(game.join(format!("p{i}")).unwrap());
        }
        let host = ids[0].clone();
        game.start(&host).unwrap();
        assert_eq!(game.phase, Phase::Round1);

        // Force deterministic cards for predictable results.
        game.players[0].card = card(13);
        game.players[1].card = card(10);
        game.players[2].card = card(10);
        game.players[3].card = card(2);
        game.num_positions = 3; // distinct ranks: 13, 10, 2

        // Rounds 1 and 2: position only, in seat order starting from current_seat.
        for round in 1..=2 {
            for _ in 0..4 {
                let current = game
                    .players
                    .iter()
                    .find(|p| p.seat == game.current_seat)
                    .unwrap()
                    .id
                    .clone();
                game.submit_guess(&current, 1, None).unwrap();
            }
            let expected = if round == 1 {
                Phase::Round2
            } else {
                Phase::Round3
            };
            assert_eq!(game.phase, expected);
        }

        // Round 3: each player guesses their actual position + rank so all are correct.
        let truth: std::collections::HashMap<String, (u8, u8)> = game
            .players
            .iter()
            .map(|p| {
                let pos = actual_position(
                    p.card.rank,
                    &game.players.iter().map(|q| q.card.rank).collect::<Vec<_>>(),
                );
                (p.id.clone(), (pos, p.card.rank))
            })
            .collect();
        for _ in 0..4 {
            let current = game
                .players
                .iter()
                .find(|p| p.seat == game.current_seat)
                .unwrap()
                .id
                .clone();
            let (pos, rank) = truth[&current];
            game.submit_guess(&current, pos, Some(rank)).unwrap();
        }

        assert_eq!(game.phase, Phase::Reveal);
        let results = game.results.as_ref().unwrap();
        assert_eq!(results.len(), 4);
        assert!(results.iter().all(|r| r.position_correct && r.rank_correct));
    }

    #[test]
    fn rejects_out_of_turn_and_bad_position() {
        let mut game = Game::new();
        let ids: Vec<String> = (0..4)
            .map(|i| game.join(format!("p{i}")).unwrap())
            .collect();
        game.start(&ids[0]).unwrap();
        game.num_positions = 3;

        let current = game
            .players
            .iter()
            .find(|p| p.seat == game.current_seat)
            .unwrap()
            .id
            .clone();
        let other = ids.iter().find(|id| **id != current).unwrap().clone();
        assert!(game.submit_guess(&other, 1, None).is_err());
        assert!(game.submit_guess(&current, 9, None).is_err());
        assert!(game.submit_guess(&current, 1, None).is_ok());
    }
}
