import { useCallback, useEffect, useRef, useState } from "react";
import type { StateView } from "./types";

const TOKEN_KEY = "numbers_token";
const ROOM_KEY = "numbers_room";

interface UseGame {
  room: string | null;
  token: string | null;
  state: StateView | null;
  error: string | null;
  connected: boolean;
  /** Create a brand-new room and join it as host. */
  createAndJoin: (name: string) => Promise<void>;
  /** Join an existing room by its code. */
  joinRoom: (name: string, code: string) => Promise<void>;
  start: () => void;
  reset: () => void;
  guess: (position: number, rank?: number) => void;
  leave: () => void;
}

export function useGame(): UseGame {
  const [token, setToken] = useState<string | null>(() =>
    localStorage.getItem(TOKEN_KEY),
  );
  const [room, setRoom] = useState<string | null>(() =>
    localStorage.getItem(ROOM_KEY),
  );
  const [state, setState] = useState<StateView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [connected, setConnected] = useState(false);
  const wsRef = useRef<WebSocket | null>(null);
  const reconnectRef = useRef<number | null>(null);

  // Tear down the socket without triggering the auto-reconnect (used on intentional
  // leave / stale-session cleanup and on effect re-runs).
  const disconnect = useCallback(() => {
    if (reconnectRef.current !== null) {
      clearTimeout(reconnectRef.current);
      reconnectRef.current = null;
    }
    const ws = wsRef.current;
    if (ws) {
      ws.onclose = null;
      ws.close();
      wsRef.current = null;
    }
  }, []);

  const connect = useCallback((rm: string, tok: string) => {
    const proto = location.protocol === "https:" ? "wss" : "ws";
    const ws = new WebSocket(
      `${proto}://${location.host}/ws?room=${rm}&token=${tok}`,
    );
    wsRef.current = ws;

    ws.onopen = () => setConnected(true);
    ws.onclose = () => {
      setConnected(false);
      // Auto-reconnect after a short delay (server holds room state in memory).
      if (reconnectRef.current === null) {
        reconnectRef.current = window.setTimeout(() => {
          reconnectRef.current = null;
          connect(rm, tok);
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

  const clearSession = useCallback(() => {
    localStorage.removeItem(TOKEN_KEY);
    localStorage.removeItem(ROOM_KEY);
    setToken(null);
    setRoom(null);
    setState(null);
  }, []);

  useEffect(() => {
    if (!token || !room) return;
    let cancelled = false;
    // Validate the stored session before opening a socket: if the server restarted or
    // the room was reaped, drop back to the join screen instead of looping forever on
    // a dead reconnect.
    (async () => {
      try {
        const res = await fetch(`/api/state?room=${room}&token=${token}`);
        if (cancelled) return;
        if (!res.ok) {
          clearSession();
          return;
        }
      } catch {
        // Network hiccup: fall through and let the socket (and its reconnect) handle it.
      }
      if (!cancelled) connect(room, token);
    })();
    return () => {
      cancelled = true;
      disconnect();
    };
  }, [token, room, connect, disconnect, clearSession]);

  const finishJoin = useCallback((code: string, tokenValue: string) => {
    localStorage.setItem(TOKEN_KEY, tokenValue);
    localStorage.setItem(ROOM_KEY, code);
    setToken(tokenValue);
    setRoom(code);
    history.replaceState(null, "", `/r/${code}`);
  }, []);

  const joinRoom = useCallback(
    async (name: string, code: string) => {
      const res = await fetch("/api/join", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ name, room: code }),
      });
      const data = await res.json();
      if (!res.ok) {
        setError(data.error ?? "Failed to join");
        return;
      }
      finishJoin(code, data.token);
    },
    [finishJoin],
  );

  const createAndJoin = useCallback(
    async (name: string) => {
      const res = await fetch("/api/rooms", { method: "POST" });
      const data = await res.json();
      if (!res.ok) {
        setError(data.error ?? "Failed to create room");
        return;
      }
      await joinRoom(name, data.room);
    },
    [joinRoom],
  );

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
    disconnect();
    clearSession();
    history.replaceState(null, "", "/");
  }, [disconnect, clearSession]);

  return {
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
  };
}
