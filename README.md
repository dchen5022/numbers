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

## Production / single-origin mode

For deployment the backend also serves the built frontend, so everything runs on one
port (no Vite proxy, no CORS):

```sh
cd frontend && npm run build && cd ..          # → frontend/dist
cd backend && cargo build --release && cd ..
STATIC_DIR=frontend/dist PORT=8080 ./backend/target/release/numbers-backend
```

`STATIC_DIR` (default `frontend/dist`) and `PORT` (default `8080`) are configurable via
env vars. To self-host with HTTPS on your own domain via a Cloudflare Tunnel, see
[DEPLOY.md](DEPLOY.md).

### Docker

```sh
docker compose up --build      # http://localhost:8080
```

This builds a single image (multi-stage: compile the SPA, compile the backend) and runs
one container — the backend serves both the static SPA and the API/WebSocket on port
8080. Point a Cloudflare Tunnel at `localhost:8080` to get HTTPS + a domain — see
[DEPLOY.md](DEPLOY.md).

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
