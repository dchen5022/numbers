# Deploying Numbers (self-hosted, Cloudflare Tunnel + HTTPS)

This guide runs the whole app as **one origin**: the Rust backend serves both the API/
WebSocket *and* the built React app, on `localhost:8080`. A Cloudflare Tunnel then
exposes it at `https://<your-domain>` with a TLS certificate Cloudflare manages for you —
no open inbound ports, no manual certs, and WebSockets work out of the box.

```
browser ──HTTPS──> Cloudflare edge ──encrypted tunnel──> cloudflared ──http──> 127.0.0.1:8080 (numbers-backend)
```

## Prerequisites

- A domain **already added to Cloudflare** (its nameservers point to Cloudflare). The
  free plan is fine. We'll use `numbers.example.com` below — replace it throughout.
- The host machine has Rust (`cargo`) and Node (`npm`) installed.
- `cloudflared` installed: <https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/downloads/>
  (e.g. on Fedora: `sudo dnf install cloudflared`, or download the binary).

## 1. Build the app

```sh
# Frontend → static files in frontend/dist
cd frontend && npm install && npm run build && cd ..

# Backend → release binary at backend/target/release/numbers-backend
cd backend && cargo build --release && cd ..
```

The backend serves whatever `STATIC_DIR` points at (default `frontend/dist`, relative to
its working directory) and listens on `PORT` (default `8080`).

Quick local check that one origin serves everything:

```sh
STATIC_DIR=frontend/dist PORT=8080 ./backend/target/release/numbers-backend
# in another terminal:
curl -s -o /dev/null -w "%{http_code}\n" http://localhost:8080/        # 200 (the SPA)
curl -s -X POST localhost:8080/api/join -H 'content-type: application/json' -d '{"name":"a"}'
```

> **Docker alternative.** If you'd rather not build on the host, skip steps 1–2 and run
> `docker compose up -d --build` from the repo root. That builds the single image
> (SPA + backend) and serves everything on `localhost:8080`. Then jump to step 3 and
> point the tunnel at `localhost:8080` exactly the same way.

## 2. Run the backend as a service (systemd)

Create `/etc/systemd/system/numbers.service` (adjust the paths/user):

```ini
[Unit]
Description=Numbers card game backend
After=network.target

[Service]
Type=simple
User=dchen
WorkingDirectory=/home/dchen/git/numbers
Environment=PORT=8080
Environment=STATIC_DIR=/home/dchen/git/numbers/frontend/dist
Environment=RUST_LOG=info
ExecStart=/home/dchen/git/numbers/backend/target/release/numbers-backend
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

```sh
sudo systemctl daemon-reload
sudo systemctl enable --now numbers
sudo systemctl status numbers          # should be active (running)
```

> Note: state is in-memory, so restarting this service ends any game in progress.

## 3. Create the Cloudflare Tunnel

```sh
# Authenticate cloudflared with your Cloudflare account (opens a browser; pick your zone).
cloudflared tunnel login

# Create a named tunnel. This writes a credentials file to ~/.cloudflared/<UUID>.json
cloudflared tunnel create numbers

# Point your hostname at the tunnel (creates a proxied CNAME DNS record automatically).
cloudflared tunnel route dns numbers numbers.example.com
```

Create `~/.cloudflared/config.yml`:

```yaml
tunnel: numbers
credentials-file: /home/dchen/.cloudflared/<UUID>.json   # path printed by `tunnel create`

ingress:
  - hostname: numbers.example.com
    service: http://localhost:8080
  - service: http_status:404      # catch-all (required as the last rule)
```

Test it in the foreground first:

```sh
cloudflared tunnel run numbers
```

Visit `https://numbers.example.com` — the lobby should load over HTTPS. Open it in a few
separate browser windows/profiles to play (identity is stored per-browser in
`localStorage`).

## 4. Run the tunnel as a service

```sh
sudo cloudflared service install   # installs + starts a systemd unit using ~/.cloudflared/config.yml
sudo systemctl status cloudflared
```

## HTTPS, certificates, and WebSockets — what's automatic

- **TLS / the certificate:** Cloudflare terminates HTTPS at its edge using a cert it
  issues and renews for your hostname. You don't install or renew anything. The
  edge↔`cloudflared` leg is the tunnel's own encrypted connection, so the
  `http://localhost:8080` origin needs no cert and no open firewall port.
- **WebSockets:** enabled by default on proxied Cloudflare hostnames and passed straight
  through the tunnel. The frontend already picks `wss://` automatically when the page is
  served over HTTPS (see `frontend/src/useGame.ts`), so `/ws` works with no extra config.
- The Cloudflare dashboard **SSL/TLS encryption mode** (Flexible/Full/etc.) doesn't apply
  to tunnels — the tunnel is independently encrypted — so you can leave it as-is.

## Updating after a code change

```sh
cd frontend && npm run build && cd ..
cd backend && cargo build --release && cd ..
sudo systemctl restart numbers
# cloudflared keeps running; no need to restart it.
```

## Troubleshooting

- **502 / "host error" at the domain:** the backend isn't running or `config.yml`'s
  `service:` port doesn't match `PORT`. Check `systemctl status numbers` and `journalctl -u numbers`.
- **Page loads but the game never updates:** WebSocket isn't connecting. Confirm the DNS
  record is **proxied** (orange cloud) and you're loading `https://` (not `http://`).
- **SPA loads but `/api/...` 404s:** you're not hitting the single-origin backend — make
  sure the tunnel points at the backend (8080), not a separate static server.
- **`cloudflared` logs:** `journalctl -u cloudflared -f`.
