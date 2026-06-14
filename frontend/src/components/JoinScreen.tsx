import { useState } from "react";

export function JoinScreen({
  onCreate,
  onJoin,
  error,
  initialCode,
}: {
  onCreate: (name: string) => void;
  onJoin: (name: string, code: string) => void;
  error: string | null;
  initialCode: string;
}) {
  const [name, setName] = useState("");
  const [code, setCode] = useState(initialCode);

  const trimmedName = name.trim();
  const trimmedCode = code.trim();

  const join = (e: React.FormEvent) => {
    e.preventDefault();
    if (trimmedName && trimmedCode) onJoin(trimmedName, trimmedCode);
  };
  const create = () => {
    if (trimmedName) onCreate(trimmedName);
  };

  return (
    <div className="center-card">
      <h1>Numbers</h1>
      <p className="muted">
        A card game for 4–8 players. You'll see everyone's card but your own — guess
        where you rank.
      </p>

      <form onSubmit={join}>
        <input
          autoFocus
          placeholder="Your name"
          value={name}
          maxLength={20}
          onChange={(e) => setName(e.target.value)}
        />
        <input
          placeholder="Room code"
          value={code}
          maxLength={6}
          autoCapitalize="characters"
          onChange={(e) => setCode(e.target.value.toUpperCase())}
        />
        <button type="submit" disabled={!trimmedName || !trimmedCode}>
          Join room
        </button>
      </form>

      <div className="or">or</div>

      <button type="button" onClick={create} disabled={!trimmedName}>
        Create new room
      </button>

      {error && <p className="error">{error}</p>}
    </div>
  );
}
