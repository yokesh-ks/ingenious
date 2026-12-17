# Pairing devices with a host

Settings → Pairing connects a phone, a tablet or another computer to the
Ingenious host on this machine (PRD 2.0 §15).

## The pairing code

- The page shows a QR code and a link, `http://<host>/pair?code=<code>`.
- The code works once and for ten minutes. Refresh issues a new one and
  the old one stops working.
- The device posts the code and a name to `POST /api/pairing/claim`. The
  host answers with a device id and a token, shown only this once. The
  host keeps only the token's SHA-256.

## Network access

- The host listens on `127.0.0.1` only. That is the default and needs no
  token.
- Turning on local network access, after a confirmation, opens a second
  listener on this machine's local network address and the same port. The
  choice is saved and comes back when the host restarts.
- A request from any address other than this machine needs a paired
  device's token, as `Authorization: Bearer <token>`, or as an
  `access_token` query parameter for a WebSocket or an event stream. The
  app's own files, the protocol handshake, shared sessions and the claim
  itself are open.

| Endpoint | What it does |
| :--- | :--- |
| `GET /api/pairing` | The link, when its code expires, the network setting, the addresses and the number of paired devices. Makes a new code when the old one expired. |
| `POST /api/pairing/refresh` | Replaces the code. |
| `PUT /api/pairing/network` | `{"network": "loopback"}` or `{"network": "lan"}`. |
| `POST /api/pairing/claim` | `{"code": "…", "name": "Ana's phone"}`; answers `{"device_id", "token"}`. |
