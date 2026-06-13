# Numbers

A small full-stack web game. Players are dealt one card each from a standard deck.
You can see **everyone's card but your own**, and you guess where your card ranks.

- **Backend:** Rust (axum, tokio, WebSockets) — `backend/`
- **Frontend:** React + Vite + TypeScript — `frontend/`

## Rules

- 4–8 players. Each is dealt one card.
- **Position 1 = highest card.** Tied ranks share a position. The number of positions =
  the number of distinct ranks dealt (e.g. 8 players with one 4-of-a-kind → 5 positions).
- When the game starts, the system shows the count of 4-of-a-kind / 3-of-a-kind / pairs
  and the number of positions.
- A random player goes first; turns pass clockwise.
- **Rounds 1 & 2:** guess your position.
- **Round 3 (final):** guess your position **and** your card's rank. Your own card is
  revealed to you right after your final guess.
- Every guess is shown to all players as a history.
- At the end, the results table shows — independently — whether each player got their
  **position** right and whether they got their **rank** right. (Suit is irrelevant.)

## Running locally

Two terminals.

**Backend** (listens on `:8080`):

```sh
cd backend
cargo run
```

**Frontend** (Vite dev server on `:5173`, proxies `/api` and `/ws` to the backend):

```sh
cd frontend
npm install
npm run dev
```

Open <http://localhost:5173> in 4+ browser tabs/windows (each tab is a player; identity
is stored in `localStorage`, so use separate windows or profiles). Join with distinct
names, then the **host** (first to join) clicks **Start**.

## Tests / checks

```sh
cd backend && cargo test && cargo clippy
cd frontend && npm run typecheck
```

## MVP limitations

- A single shared game (no multiple rooms). The host can click **New game** from the
  results screen to return everyone to the lobby and re-deal.
- State is in-memory; restarting the backend clears the game.
- If a player disconnects on their turn, play waits for them (no auto-skip); they're
  shown as offline and can reconnect.
