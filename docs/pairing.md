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
- The claim is the one write the host takes from another site's page
  without a token, since the one-time code is its proof. The Chrome
  extension claims from its own origin this way.

## Paired devices

- The page lists every paired device with its name, its kind (sent as
  `platform` when it pairs, such as `android`, `web` or `extension`) and
  when the host last saw it.
- Rename changes the name the list shows.
- Revoke, after a confirmation, stops the device's token from working and
  closes its open connections at once, WebSockets and event streams
  included. A revoked device stays in the list so you can see it was
  revoked; pairing it again gives it a new token.

## The Chrome extension

Paste the link, or the code alone for the host on this computer, into the
extension's side panel. It claims the code with the platform `extension`,
keeps the token in the extension's own storage, and shakes hands with it
when the panel opens and every minute while it stays open. When the host
answers 401 (from another computer) or answers for no device (from this
one), the extension forgets the token and says the browser was revoked.
Unpair in the panel revokes the device on the host when the panel can
reach the host on its own computer, and forgets it either way.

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
- Any paired device may read the shared interface preferences,
  `GET /api/settings/interface`, whatever it has been granted, so every
  surface shows the language chosen on the host (#641, #654). Only this
  machine may change them.

## The handshake and remote capabilities

Every UI shakes hands before it uses the host (PRD 2.0 §5, §17):

1. The UI sends `POST /api/protocol/handshake` with its protocol versions,
   the protocol capabilities it knows and the remote capabilities it would
   like (`requested`). A paired device sends its token as
   `Authorization: Bearer <token>`.
2. The host answers with its own protocol info (`host`), the remote
   capabilities it grants (`granted`) and the device's id. This machine is
   granted everything it asks for. A paired device is granted only what it
   asked for of what the user turned on for it, which is nothing until the
   user does. A request from another machine without a valid token gets
   401.
3. The UI agrees on a version from `host`, as before. A host from before
   the handshake answers 404, and the UI falls back to `GET /api/protocol`
   with nothing granted.

The remote capabilities are `chat`, `workbench_view`, `workbench_control`,
`terminal`, `file_operations`, `bot_approvals` and `usage`. The host checks
every request from another device against them, not only the handshake:

| Request | Needs |
| :--- | :--- |
| Settings, packages, pairing, devices, remote control, skills, folder picker | This machine only |
| Any path with `terminal` | `terminal` |
| Any path with `file`, `files`, `directory` or `search` | `file_operations` |
| `/api/usage`, session stats | `usage` |
| `/api/inbox`, approvals | `bot_approvals` |
| `/ws`, chats, chat folders, sessions (not their git, changes or worktree) | `chat` |
| Any other read (`GET`), previews | `workbench_view` |
| Any other change | `workbench_control` |

A request without the capability gets 403.

## Remote Control

Settings → Remote Control turns each capability on or off per device. Every
one is off for a new device. Each device also has an approval policy:

- **Ask me before each change** (the default): a change from the device,
  meaning any request that is not `GET`, `HEAD` or `OPTIONS`, waits until
  someone allows it on this machine. It is refused after two minutes with no
  answer, or at once when the device is revoked. Reading is never held.
- **Always allow**: changes go through at once, within the capabilities
  that are on.

Changing a device's access closes its open connections, so it reconnects
and the handshake grants what it may do now.

The host records every change a device made, every request it was refused,
and every live connection it opened (`/ws`), keeping the newest 1,000.
Settings shows the newest 50. While a device is connected or a change is
waiting, the header shows how many, and links to Remote Control.

| Endpoint | What it does |
| :--- | :--- |
| `GET /api/pairing` | The link, when its code expires, the network setting, the addresses and the number of paired devices. Makes a new code when the old one expired. |
| `POST /api/pairing/refresh` | Replaces the code. |
| `PUT /api/pairing/network` | `{"network": "loopback"}` or `{"network": "lan"}`. |
| `POST /api/pairing/claim` | `{"code": "…", "name": "Ana's phone", "platform": "android"}`; answers `{"device_id", "token"}`. |
| `GET /api/devices` | Every paired device, newest first. |
| `PUT /api/devices/{id}/name` | `{"name": "Work phone"}`. |
| `POST /api/devices/{id}/revoke` | Revokes the device and closes its connections. |
| `PUT /api/devices/{id}/access` | `{"capabilities": ["chat"], "policy": "ask_for_changes"}` or `"always_allow"`; closes the device's connections. |
| `GET /api/remote-control` | Every device's access, the changes waiting, the newest 50 audit entries and how many devices are connected. |
| `POST /api/remote-control/approvals/{id}` | `{"approve": true}` allows a waiting change; `false` refuses it. |
