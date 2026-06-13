import type { StateView } from "../types";
import { rankLabel } from "./CardView";

export function Results({
  state,
  onReset,
}: {
  state: StateView;
  onReset: () => void;
}) {
  const results = state.results ?? [];
  const nameOf = (id: string) =>
    state.players.find((p) => p.id === id)?.name ?? "?";

  return (
    <div className="results">
      <h2>Results</h2>
      <table>
        <thead>
          <tr>
            <th>Player</th>
            <th>Card</th>
            <th>Actual position</th>
            <th>Guessed position</th>
            <th>Guessed card</th>
          </tr>
        </thead>
        <tbody>
          {results.map((r) => (
            <tr key={r.playerId}>
              <td>
                {nameOf(r.playerId)}
                {r.playerId === state.you.id && " (you)"}
              </td>
              <td>{rankLabel(r.actualRank)}</td>
              <td>{r.actualPosition}</td>
              <td className={r.positionCorrect ? "correct" : "wrong"}>
                {r.guessedPosition ?? "—"} {r.positionCorrect ? "✓" : "✗"}
              </td>
              <td className={r.rankCorrect ? "correct" : "wrong"}>
                {r.guessedRank != null ? rankLabel(r.guessedRank) : "—"}{" "}
                {r.rankCorrect ? "✓" : "✗"}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {state.you.isHost && (
        <button onClick={onReset}>New game (back to lobby)</button>
      )}
    </div>
  );
}
