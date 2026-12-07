# Vynl Listen relay

Small WebSocket relay for Vynl "Listen Together". It runs on Cloudflare Workers with
`workers-rs` and one SQLite-backed Durable Object per room.

Audio never passes through it. Clients play/stream normally; the relay only forwards
small JSON control messages (room state, playhead ticks, requests, presence).

## Deploy

```sh
cd relay
npx wrangler login
npx wrangler deploy
```

## Dev

```sh
cd relay
npx wrangler dev   # ws://127.0.0.1:8787
```

Set the app's relay URL to the deployed worker (or local dev URL).

## Protocol (v1)

- Connect: `GET /jam/{CODE}?create=1|0&name=<name>&v=1` as WebSocket upgrade.
- Codes: 6 chars from `ABCDEFGHJKMNPQRSTUVWXYZ23456789`.
- Keepalive: send `ping` text, runtime answers `pong`.
- Server messages: `welcome`, `members`, `control`, `state`, `tick`, `req`, `pong`, `error`, `ended`.
- Client messages: `ping {c}`, `state`, `tick`, `control {on}`, `req {cmd}`, `end`, `bye`.
- Only host can send `state/tick/control/end`; guests send `req`.
- Room is deleted after 5 minutes empty.
