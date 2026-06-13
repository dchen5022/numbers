import { useState } from "react";
import { rankLabel } from "./CardView";

const MAX_RANK = 13;

export function GuessForm({
  numPositions,
  isFinalRound,
  onGuess,
}: {
  numPositions: number;
  isFinalRound: boolean;
  onGuess: (position: number, rank?: number) => void;
}) {
  const [position, setPosition] = useState<number>(1);
  const [rank, setRank] = useState<number>(MAX_RANK);

  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    onGuess(position, isFinalRound ? rank : undefined);
  };

  return (
    <form className="guess-form" onSubmit={submit}>
      <label>
        My position
        <select
          value={position}
          onChange={(e) => setPosition(Number(e.target.value))}
        >
          {/* Create range 1..=numPositions */}
          {Array.from({ length: numPositions }, (_, i) => i + 1).map((p) => (
            <option key={p} value={p}>
              {p}
              {p === 1 ? " (highest)" : ""}
            </option>
          ))}
        </select>
      </label>
      {isFinalRound && (
        <label>
          My card
          <select value={rank} onChange={(e) => setRank(Number(e.target.value))}>
            {/* Create range MAX_RANK..=1 */}
            {Array.from({ length: 13 }, (_, i) => MAX_RANK - i).map((r) => (
              <option key={r} value={r}>
                {rankLabel(r)}
              </option>
            ))}
          </select>
        </label>
      )}
      <button type="submit">{isFinalRound ? "Lock in final guess" : "Submit guess"}</button>
    </form>
  );
}
