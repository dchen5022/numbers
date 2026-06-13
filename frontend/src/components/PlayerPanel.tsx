import type { PlayerView } from "../types";
import { CardView, rankLabel } from "./CardView";

export function PlayerPanel({
  player,
  isYou,
}: {
  player: PlayerView;
  isYou: boolean;
}) {
  return (
    <div className={`player-panel ${player.isCurrentTurn ? "active-turn" : ""}`}>
      <div className="player-header">
        <span className="player-name">
          {player.name}
          {isYou && " (you)"}
        </span>
        {!player.connected && <span className="badge">offline</span>}
        {player.isCurrentTurn && <span className="badge turn">their turn</span>}
      </div>
      <CardView card={player.card} />
      <div className="guess-history">
        {player.guesses.length === 0 && <span className="muted">no guesses yet</span>}
        {player.guesses.map((g) => (
          <div key={g.round} className="guess-row">
            R{g.round}: pos {g.position}
            {g.rank != null && <> · card {rankLabel(g.rank)}</>}
          </div>
        ))}
      </div>
    </div>
  );
}
