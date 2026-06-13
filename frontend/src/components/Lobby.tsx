import type { StateView } from "../types";

export function Lobby({
  state,
  onStart,
}: {
  state: StateView;
  onStart: () => void;
}) {
  const { players, you, numPlayers, minPlayers, maxPlayers } = state;
  const canStart = numPlayers >= minPlayers && numPlayers <= maxPlayers;

  return (
    <div className="center-card">
      <h1>Lobby</h1>
      <p className="muted">
        {numPlayers} / {maxPlayers} players (need at least {minPlayers})
      </p>
      <ul className="player-list">
        {players.map((p) => (
          <li key={p.id}>
            {p.name}
            {p.id === you.id && " (you)"}
            {state.you.isHost && p.id === you.id && " — host"}
            {!p.connected && " — disconnected"}
          </li>
        ))}
      </ul>
      {you.isHost ? (
        <button onClick={onStart} disabled={!canStart}>
          {canStart ? "Start game" : `Waiting for ${minPlayers - numPlayers} more…`}
        </button>
      ) : (
        <p className="muted">Waiting for the host to start…</p>
      )}
    </div>
  );
}
