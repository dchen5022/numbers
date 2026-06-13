import { useCallback, useEffect, useRef, useState } from "react";
import type { StateView } from "./types";

const TOKEN_KEY = "numbers_token";

interface UseGame {
  token: string | null;
  state: StateView | null;
  error: string | null;
  connected: boolean;
  join: (name: string) => Promise<void>;
  start: () => void;
  reset: () => void;
  guess: (position: number, rank?: number) => void;
  leave: () => void;
}

export function useGame(): UseGame {
  const [token, setToken] = useState<string | null>(() =>
    localStorage.getItem(TOKEN_KEY),
  );
  const [state, setState] = useState<StateView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [connected, setConnected] = useState(false);
  const wsRef = useRef<WebSocket | null>(null);
  const reconnectRef = useRef<number | null>(null);

  const connect = useCallback((tok: string) => {
    const proto = location.protocol === "https:" ? "wss" : "ws";
    const ws = new WebSocket(`${proto}://${location.host}/ws?token=${tok}`);
    wsRef.current = ws;

    ws.onopen = () => setConnected(true);
    ws.onclose = () => {
      setConnected(false);
      // Auto-reconnect after a short delay (server holds state in memory).
      if (reconnectRef.current === null) {
        reconnectRef.current = window.setTimeout(() => {
          reconnectRef.current = null;
          connect(tok);
        }, 1000);
      }
    };
    ws.onmessage = (ev) => {
      const msg = JSON.parse(ev.data);
      if (msg.type === "State") {
        const { type, ...rest } = msg;
        void type;
        setState(rest as StateView);
        setError(null);
      } else if (msg.type === "Error") {
        setError(msg.message);
      }
    };
  }, []);

  useEffect(() => {
    if (token) connect(token);
    return () => {
      if (reconnectRef.current !== null) clearTimeout(reconnectRef.current);
      wsRef.current?.close();
    };
  }, [token, connect]);

  const join = useCallback(async (name: string) => {
    const res = await fetch("/api/join", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ name }),
    });
    const data = await res.json();
    if (!res.ok) {
      setError(data.error ?? "Failed to join");
      return;
    }
    localStorage.setItem(TOKEN_KEY, data.token);
    setToken(data.token);
  }, []);

  const send = useCallback((payload: object) => {
    const ws = wsRef.current;
    if (ws && ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify(payload));
    }
  }, []);

  const start = useCallback(() => send({ type: "Start" }), [send]);
  const reset = useCallback(() => send({ type: "Reset" }), [send]);
  const guess = useCallback(
    (position: number, rank?: number) =>
      send({ type: "Guess", position, rank: rank ?? null }),
    [send],
  );

  const leave = useCallback(() => {
    localStorage.removeItem(TOKEN_KEY);
    wsRef.current?.close();
    setToken(null);
    setState(null);
  }, []);

  return { token, state, error, connected, join, start, reset, guess, leave };
}
