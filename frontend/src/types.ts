// Mirrors the server-side StateView DTOs (see backend/src/messages.rs).

export type Suit = "clubs" | "diamonds" | "hearts" | "spades";

export interface Card {
  rank: number; // 1..13 (1=A,11=J,12=Q,13=K)
  suit: Suit;
}

export type Phase = "lobby" | "round1" | "round2" | "round3" | "reveal";

export interface GuessView {
  round: number;
  position: number;
  rank: number | null;
}

export interface PlayerView {
  id: string;
  name: string;
  seat: number;
  isHost: boolean;
  connected: boolean;
  card: Card | null;
  guesses: GuessView[];
  isCurrentTurn: boolean;
}

export interface YouView {
  id: string;
  name: string;
  seat: number;
  isHost: boolean;
  card: Card | null;
  isCurrentTurn: boolean;
}

export interface Groupings {
  four: number;
  three: number;
  pair: number;
}

export interface PlayerResult {
  playerId: string;
  actualRank: number;
  actualPosition: number;
  guessedPosition: number | null;
  guessedRank: number | null;
  positionCorrect: boolean;
  rankCorrect: boolean;
}

export interface StateView {
  phase: Phase;
  you: YouView;
  players: PlayerView[];
  numPlayers: number;
  minPlayers: number;
  maxPlayers: number;
  numPositions: number;
  groupings: Groupings;
  currentRound: number | null;
  results: PlayerResult[] | null;
}

export type ServerMessage =
  | { type: "State";[k: string]: unknown } // State fields are flattened into the object
  | { type: "Error"; message: string };
