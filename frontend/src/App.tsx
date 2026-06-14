import { useMemo } from "react";
import { useGame } from "./useGame";
import { JoinScreen } from "./components/JoinScreen";
import { Lobby } from "./components/Lobby";
import { GuessForm } from "./components/GuessForm";
import { PlayerPanel } from "./components/PlayerPanel";
import { Results } from "./components/Results";

export default function App() {
  const {
    room,
    token,
    state,
    error,
    connected,
    createAndJoin,
    joinRoom,
    start,
    reset,
    guess,
    leave,
  } = useGame();

  // A shared invite link looks like /r/ABCD — prefill the join form from it.
  const initialCode = useMemo(() => {
    const m = location.pathname.match(/^\/r\/([A-Za-z0-9]+)/);
    return m ? m[1].toUpperCase() : "";
  }, []);

  if (!token) {
    return (
      <JoinScreen
        onCreate={createAndJoin}
        onJoin={joinRoom}
        error={error}
        initialCode={initialCode}
      />
    );
  }

  if (!state) {
    return (
      <div className="center-card">
        <p className="muted">{connected ? "Loading…" : "Connecting…"}</p>
        <button className="link" onClick={leave}>
          Leave
        </button>
      </div>
    );
  }

  if (state.phase === "lobby") {
    return (
      <>
        <Lobby state={state} roomCode={room} onStart={start} onLeave={leave} />
        {error && <p className="error center">{error}</p>}
      </>
    );
  }

  const { players, you, groupings, numPositions, currentRound, phase } = state;
  const isFinalRound = phase === "round3";
  const sorted = [...players].sort((a, b) => a.seat - b.seat);

  return (
    <div className="board">
      <header className="board-header">
        <h1>Numbers</h1>
        <div className="info-grid">
          <span>Players: {state.numPlayers}</span>
          <span>Positions: {numPositions}</span>
          <span>4-of-a-kind: {groupings.four}</span>
          <span>3-of-a-kind: {groupings.three}</span>
          <span>Pairs: {groupings.pair}</span>
          {phase !== "reveal" && <span>Round: {currentRound} of 3</span>}
        </div>
        {!connected && <p className="error">Reconnecting…</p>}
      </header>

      {phase === "reveal" ? (
        <Results state={state} onReset={reset} />
      ) : (
        <>
          <div className="turn-banner">
            {you.isCurrentTurn ? (
              <strong>Your turn — make your guess.</strong>
            ) : (
              <span>
                Waiting for{" "}
                <strong>
                  {players.find((p) => p.isCurrentTurn)?.name ?? "…"}
                </strong>{" "}
                to guess.
              </span>
            )}
          </div>

          {you.isCurrentTurn && (
            <GuessForm
              numPositions={numPositions}
              isFinalRound={isFinalRound}
              onGuess={guess}
            />
          )}

          <div className="players-grid">
            {sorted.map((p) => (
              <PlayerPanel key={p.id} player={p} isYou={p.id === you.id} />
            ))}
          </div>

          {error && <p className="error">{error}</p>}
        </>
      )}
    </div>
  );
}
