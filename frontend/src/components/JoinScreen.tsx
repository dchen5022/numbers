import { useState } from "react";

export function JoinScreen({
  onJoin,
  error,
}: {
  onJoin: (name: string) => void;
  error: string | null;
}) {
  const [name, setName] = useState("");

  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    if (name.trim()) onJoin(name.trim());
  };

  return (
    <div className="center-card">
      <h1>Numbers</h1>
      <p className="muted">
        A card game for 4–8 players. You'll see everyone's card but your own — guess
        where you rank.
      </p>
      <form onSubmit={submit}>
        <input
          autoFocus
          placeholder="Your name"
          value={name}
          maxLength={20}
          onChange={(e) => setName(e.target.value)}
        />
        <button type="submit" disabled={!name.trim()}>
          Join game
        </button>
      </form>
      {error && <p className="error">{error}</p>}
    </div>
  );
}
