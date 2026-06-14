import { useState } from "react";
import type { StateView } from "../types";

export function Lobby({
  state,
  roomCode,
  onStart,
  onLeave,
}: {
  state: StateView;
  roomCode: string | null;
  onStart: () => void;
  onLeave: () => void;
}) {
  const { players, you, numPlayers, minPlayers, maxPlayers } = state;
  const canStart = numPlayers >= minPlayers && numPlayers <= maxPlayers;
  const [copied, setCopied] = useState(false);

  const copyInvite = async () => {
    if (!roomCode) return;
    const link = `${location.origin}/r/${roomCode}`;
    try {
      await navigator.clipboard.writeText(link);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // Clipboard unavailable (e.g. insecure context); ignore.
    }
  };

  return (
    <div className="center-card">
      <h1>Lobby</h1>
      {roomCode && (
        <div className="room-code">
          <span className="muted">Room code</span>
          <strong>{roomCode}</strong>
          <button className="link" onClick={copyInvite}>
            {copied ? "Copied!" : "Copy invite link"}
          </button>
        </div>
      )}
      <p className="muted">
        {numPlayers} / {maxPlayers} players (need at least {minPlayers})
      </p>
      <ul className="player-list">
        {players.map((p) => (
          <li key={p.id}>
            {p.name}
            {p.id === you.id && " (you)"}
            {p.isHost && " — host"}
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
      <button className="link" onClick={onLeave}>
        Leave
      </button>
    </div>
  );
}
