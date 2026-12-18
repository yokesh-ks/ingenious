# Bots

Bots are local-first AI teammates (PRD 2.0 §9). This folder documents each
part as it lands.

## Roster (#518)

The rail's **Bots** page lists every bot by name with a DotMatrix showing
what it is doing: idle, working (its chat is running) or waiting for
approval. Each row shows the bot's engine, approval mode, model (or the
default model), workspace folder and connected apps, with **Edit** and
**Remove**. Removing a bot asks once more and keeps its folder and past
chats.

A bot stores the PRD fields:

- **Name** (required, at most 60 characters) and **persona**, the bot's
  system instruction.
- **Model**: a provider, model and reasoning effort of its own, or the
  saved default.
- **Workspace folder**: a full path. Left empty, a new bot gets
  `<data folder>/bots/<id>`; an edited bot keeps its folder. The folder is
  made if it doesn't exist.
- **Approval mode**: Ask, Auto-edit or Full-auto. Changing it also changes
  the bot's chat, once it has one.
- **Engine**: `ingenious` for now; third-party CLI engines come with #520.
- **Connected apps**: app ids, lower-cased and without repeats.

Host routes: `GET`/`POST /api/bots`, `GET`/`PUT`/`DELETE /api/bots/{id}`
and `GET /api/bots/engines`. The table is `bots` (migration 0550).

## A bot's computer (#532)

Every session a bot works in (its own chat, a channel's session and a
gateway chat) runs its commands on the bot's **computer**:

- **Isolated container** (the default). Commands run in a Docker container
  built on the execution backend of #516: only the session's folders are
  mounted, at the same paths, and there is no network. The image is
  `buildpack-deps:bookworm` unless the bot names another, such as
  `rust:1.85`. The container sleeps (stops and removes itself) after 30
  minutes without a command and wakes on the next one; editing the bot's
  computer stops its containers at once. If Docker isn't running, the
  bot's commands fail and say why. A bot in a container never falls back to
  this computer.
- **This computer**. Commands run in the usual sandbox on this computer.
  Moving a bot here needs an explicit opt-in: the form shows a warning that
  the bot can then read, change and delete anything the account can, and
  the request must carry `host_ok: true`, or it is refused with
  `bot_host_needs_consent`. A bot already on this computer stays there when
  edited without asking again.

A CLI engine (#520) runs its own tools on this computer, so a bot on one
must use this computer (`bot_engine_needs_host` otherwise). Bots on a CLI
engine from before this change were moved to this computer by migration
0566, since that is where they already ran.

`SaveBot` takes `computer` (`container` or `host`), `computer_image` (empty
for the default; left out keeps it) and `host_ok`; `Bot` returns
`computer` and `computer_image`. `GET /api/bots/computers` says whether
Docker answers here, the default image and how long a container waits
before it sleeps.

## Chat (#519)

**Chat** on a roster row opens the bot's own chat at `/bots/<id>`. The
first time, the host makes a chat session titled after the bot, in the
bot's workspace folder, with the bot's model (or the saved default) and
approval mode; later it reopens the same chat. A chat removed from the
Chats list is made again the next time.

The chat runs on the session engine, so replies stream with tool calls,
subagent calls and approval cards like any chat, and its transcript is
kept with the session. The bot's name and persona are the chat's
instructions, in place of `AGENTS.md`.

Editing a bot carries over to its chat: the approval mode at once, and the
model, folder and persona from the next message (a chat in the middle of a
turn takes them once it opens again). Removing a bot keeps its chat in the
Chats list as an ordinary chat.

Host route: `POST /api/bots/{id}/chat` returns the chat session. A paired
device needs the Chat capability to open it.

## What a bot has learned (#531)

The bot's chat page has a **What it has learned** section:

- **Profile.** What the bot knows about the user, kept in `bot_profiles`.
  Every session of the bot (its chat, its channel sessions and its gateway
  chats) is told it after the persona. Saving it closes the bot's idle
  sessions, so each opens again with the new profile; a running one takes
  it when it next opens. At most 4000 characters (`bot_profile_too_long`).
- **Memory entries.** The entries that the bot's own sessions saved with
  `memory_save` (#508), newest first, each with Edit and Delete. Entries
  from other sessions are not the bot's (`bot_memory_not_found`). They also
  show with every other entry under Settings > Rules & Memory.
- **Search.** What was said in the bot's sessions, found by its words
  (the full-text index of #507). The bot's sessions also show in the
  command palette's Messages group.

| Method | Path | What it does |
| --- | --- | --- |
| GET | `/api/bots/{id}/memory` | The profile and the bot's entries |
| PUT | `/api/bots/{id}/profile` | Saves the profile |
| PUT, DELETE | `/api/bots/{id}/memory/{entry}` | Edits or deletes one of its entries |
| GET | `/api/bots/{id}/sessions/search?q=` | Its sessions that match, best first |

## Audit log (#533)

Every bot action is recorded in `bot_audit`, with its actor (`bot`, or
`user` for an answer to an approval), action, target and time:

| Action | Target | Detail |
| --- | --- | --- |
| `tool_call` | The tool | Its arguments, shortened to 500 characters |
| `approval_requested` | The command, the file, or the kind of approval | |
| `approval_approve`, `approval_deny`, `approval_always_allow` | What was asked | |
| `message_sent` | `platform:chat`, for a gateway reply | The message, shortened |

The host records tool calls and approvals as the bot's sessions (its chat,
its channel sessions and its gateway chats) publish them, and a gateway
records each reply it sends. The log outlives its bot. The bot's chat page
shows it newest first, 50 at a time, with **Download CSV**.

| Method | Path | What it does |
| --- | --- | --- |
| GET | `/api/bots/{id}/audit?before=&limit=` | A page of entries, newest first |
| GET | `/api/bots/{id}/audit/export` | The whole log as CSV |

## Toolsets (#526)

A bot's toolsets decide which tools it may use in its chat. Turn them on
and off with the wrench button in the bot's chat, or with
`PUT /api/bots/{id}/toolsets`. See [Toolsets and the tool bridge](../toolsets.md).

## CLI agent engines (#520)

A bot can run on an installed CLI agent instead of Ingenious's own agent,
using that tool's existing login. The engine list offers Claude Code
(`claude -p`), Codex CLI (`codex exec`), Gemini CLI (`gemini -p`), opencode
(`opencode run`) and Aider (`aider --yes --message`). Each is available when
its program is on `PATH`; one that isn't installed is listed as not
installed. **Custom binary** takes a full path, saved as `custom:/path`.

Each message runs the tool once in the bot's folder. A CLI keeps no memory
between runs, so the prompt holds the bot's persona, the conversation so far
and the new message. A known CLI gets the prompt as its last argument; a
custom binary reads it on standard input. What the tool prints streams back
as the reply. If the tool exits with an error, the turn fails with the end
of what it printed on standard error. If the program cannot be found, the
turn fails with "… could not be found at …; install it or choose another
engine for this bot".

The engine works as a provider of the bot's own and is not offered in model
pickers. The tool does its own work in the folder, so Ingenious's tool rows
and approval cards don't apply to it. Changing the engine moves the bot's
chat to it the next time the chat opens.

## Channels (#521)

A channel is a place such as Work, Personal or one per project. Each keeps
its own transcript, instructions, folder, roster of bots and responder
rules. Open **Bots → Channels** to add one.

When you post in a channel, the responder rules pick the bot that answers:

1. a bot you **@mention** by name (the longest matching name wins);
2. otherwise the first **rule** whose keyword the message holds, ignoring case;
3. otherwise the channel's **default bot**;
4. otherwise the first bot in the roster.

Each bot answers a channel in a session of its own, titled "Bot in Channel",
that works in the channel's folder with the bot's persona, engine or model
and approval mode, plus the channel's instructions. The bot is shown what
was said in the channel since it last spoke. Its reply joins the transcript,
with a link to the session so its tool rows and approvals can be followed.
One bot answers at a time; posting while one answers is refused.

API: `GET/POST /api/bot-channels`, `GET/PUT/DELETE /api/bot-channels/{id}`,
`GET/POST /api/bot-channels/{id}/messages`.

## Several bots in a room (#522)

- **@Name** sends a message to that bot, whatever the rules say.
- **Handoff:** when a bot's reply @mentions another bot in the channel, that
  bot answers next, seeing what was said since it last spoke.
- **Auto mode** (in the channel's settings): the bots take turns round the
  roster by themselves. A bot ends the run by finishing its reply with
  `[done]`, which is taken out of the transcript.
- The **turn limit** (1 to 20, 6 by default) caps the bot replies one
  message of yours leads to, handoffs included; the transcript then says the
  run stopped, and posting again goes on.
- **Stop** on the channel page (`POST /api/bot-channels/{id}/stop`) stops
  the bot answering now, and no bot takes the next turn.

## Routines (#523)

A bot's routine is a scheduled task (PRD 2.0 §10) that sends its prompt to
the bot's own chat, with the bot's engine or model, on the host's
scheduler. Add one from **Routines** above the bot's chat: give it a name,
a prompt and a repeat rule. **A new routine starts paused**; press Resume on
the bot's page, or in Scheduled, to let it run. Routines also show in
Scheduled with every other task. Removing a bot pauses its routines.

API: `GET/POST /api/bots/{id}/routines` (body: `name`, `prompt`, `rule`).

## Skills from experience (#524)

Every bot is told that, after a task it expects to repeat, or when it finds
a better way to follow a skill it used, it may propose a skill with
`skill_save`: a new one, or the changed skill with `replace: true`. The
proposal shows in the chat as an approval card with the skill's diff, and
nothing is saved unless the user approves it. An approved skill is saved
with a version (see Settings → Skills → Versions), so a change can be
compared and undone.

Drafts are checked against the Agent Skills format before the card shows:
`SKILL.md` needs frontmatter with a kebab-case `name` (the folder's name,
at most 64 characters) and a `description` of at most 1,024 characters;
`license`, `compatibility` (at most 500 characters), `metadata` and
`allowed-tools` are the only other fields allowed.

## Messaging gateways (#527)

A gateway lets a bot answer people in a messaging app: Telegram, Discord,
Slack or email (#529); WhatsApp and Signal follow (#530). Open **Bots →
Messaging gateways** to add one. **Settings → Bots** shows each gateway and
whether it is working.

1. In Telegram, ask BotFather for a new bot and copy the token it gives.
2. Add a gateway, pick the bot that answers, and paste the token. The host
   checks the token with Telegram and shows the bot's `@username`. The token
   is kept in the secret store and never sent back to the app.

While a gateway is on, the server reads its new messages with Telegram's
long polling, so nothing on this computer has to accept connections from
the internet. Each Telegram chat continues in its own chat session of the
bot, in the bot's folder, titled "*Bot* on Telegram: *chat*", with the
bot's persona, toolsets and skills; you can open that session in the app.
Messages go through the agent as if typed in the app, so `/init` and
`/review` work the same. The gateway adds:

| Command | What it does |
| --- | --- |
| `/start`, `/help` | Says what the bot can do |
| `/new` | Starts a new conversation in that chat |
| `/stop` | Stops the reply being written |

A chat that sends a message while the bot is still answering is told to
wait or send `/stop`. The gateway page lists each gateway's chats; **Forget**
does what `/new` does. When Telegram cannot be reached the gateway shows why
and tries again every few seconds. Removing a bot removes its gateways.

### Who can message the bot (#528)

Only paired people are answered. Each gateway has an access mode:

- **Paired people, new people get a code** (the default). Someone new is sent
  a six-digit pairing code instead of a reply. Open **People** on the
  gateway, check the code matches the one they were sent, and **Approve**;
  they're told they're paired and answered from then on. Codes work for an
  hour, a sender keeps the same code while it lasts, and at most 20 codes
  wait at once.
- **Paired people only**. Everyone not already paired is turned away without
  a code.

**People** lists paired people; removing one makes them a stranger again.

### Discord, Slack and email (#529)

Each platform's secrets are kept in the secret store and never sent back;
the host checks them when the gateway is saved and shows the account they
belong to.

- **Discord.** Create an application in the Discord Developer Portal, add a
  bot, switch on its *Message Content* intent, invite it to your server, and
  paste the bot token. The host listens on Discord's live gateway (an
  outgoing websocket). The bot answers direct messages, and in a server
  only messages that mention it. Replies longer than 2,000 characters are
  split.
- **Slack.** Create a Slack app with *Socket Mode* on, give its bot the
  `chat:write`, `im:history` and `channels:history` scopes (`users:read`
  shows people's names), subscribe it to the `message.im` and
  `message.channels` events, and install it. Paste the bot token
  (`xoxb-`) and an app-level token (`xapp-`) with `connections:write`.
  The bot answers direct messages, and in channels only messages that
  mention it. Slack keeps `/` for its own commands, so the gateway's
  commands also start with `!`: `!new`, `!stop`, `!help`.
- **Email.** Give the address, the IMAP and SMTP servers (ports 993 and 465
  unless you say otherwise; any other SMTP port uses STARTTLS), the sign-in
  name if it isn't the address, and the password or an app password. Every
  connection uses TLS, checked against the system's certificates. The inbox
  is checked every half minute; mail that was there when the gateway first
  started is left alone, and mail is not marked as read. Each sender is a
  chat. Replies keep the subject (`Re: …`) and answer the mail, and only
  the words above the quoted mail are passed to the bot. Mailing lists,
  automatic mail and the account's own mail are never answered, and replies
  are marked as automatic, so two answering machines cannot write to each
  other forever.

### WhatsApp and Signal (#530)

- **WhatsApp.** Uses Meta's WhatsApp Business Cloud API. In a Meta app with
  the WhatsApp product, copy the *phone number ID*, make a permanent access
  token for a system user of the business account, and copy the app secret
  from the app's basic settings; give all three when adding the gateway.
  Meta delivers messages to a webhook, so the server must be reachable at a
  public HTTPS address, for example through a tunnel such as Cloudflare
  Tunnel or ngrok. After saving, the gateway shows its callback path
  (`/api/hooks/whatsapp/{id}`) and a verify token it made: in the app's
  WhatsApp configuration, give the public address followed by that path and
  the verify token, then subscribe to the `messages` field. The webhook
  needs no device token, but every delivery must be signed with the app
  secret (`X-Hub-Signature-256`) and anything else is refused. Text messages
  are answered; replies longer than 4,096 characters are split. WhatsApp
  only lets a business reply freely for 24 hours after a person writes.
  Deliveries that arrive while the gateway is off are refused, so Meta
  tries them again later.
- **Signal.** Signal has no bot API, so the gateway talks to a
  [signal-cli REST service](https://github.com/bbernhard/signal-cli-rest-api)
  running beside the server, with the bot's number registered or linked in
  it. Give the number in international form (`+447700900123`) and, if the
  service is not at `http://localhost:8080`, its address; any address off
  this computer must use HTTPS. A token is only needed when a proxy in front
  of the service asks for one. The gateway reads new messages every second
  or so (or from the service's live stream in `json-rpc` mode) and answers
  direct messages only. Replies longer than 2,000 characters are split.

Sessions are titled "*Bot* on *Platform*: *chat*". When a platform cannot be
reached the gateway shows why and connects again after a few seconds.

| API | |
| --- | --- |
| `GET`, `POST /api/gateways` | List, or add (`platform`: `telegram`, `discord`, `slack`, `email`, `whatsapp` or `signal`; `name`, `bot_id`, `token` (optional for Signal), `enabled`, `access`: `pairing` or `allowlist`; `app_token`: Slack's app-level token or WhatsApp's app secret; `settings`: email's `address`, `imap_host`, `smtp_host`, and optionally `username`, `imap_port`, `smtp_port`; WhatsApp's `phone_number_id`; Signal's `number` and optionally `service`) |
| `GET`, `PUT`, `DELETE /api/gateways/{id}` | Read, edit (a missing `token`, `app_token` or `settings` keeps the stored one), remove |
| `GET /api/gateways/{id}/chats` | The chats it has answered, newest first |
| `DELETE /api/gateways/{id}/chats/{chat}` | Forget a chat's conversation |
| `GET /api/gateways/{id}/senders`, `DELETE …/senders/{sender}` | Paired people; remove one |
| `GET /api/gateways/{id}/pairings` | Pairing codes waiting for approval |
| `POST`, `DELETE /api/gateways/{id}/pairings/{code}` | Approve or decline a code |
| `GET`, `POST /api/hooks/whatsapp/{id}` | Meta's subscription check and message deliveries for a WhatsApp gateway; open to other devices, checked by the verify token and the app secret's signature |

## Connected apps (#534)

Settings → Connected Apps connects GitHub, Slack and Google Calendar for
bots. Each app connects through an OAuth app the user makes (its client id
and secret are kept in the secret store, with the redirect URL the page
shows), or, for GitHub and Slack, with a personal access token. Sign-ins
use PKCE and a one-time state; Revoke signs out at the app where it can and
forgets the token here.

Each connected app's actions are tools in the toolset `rpc:app-<id>`,
offered only to bots that list the app among their connected apps. Every
action is asked about before it runs, in every approval mode, unless the
user turns "Ask before each action" off for that app; then it follows the
bot's approval mode. Tokens that run out are renewed with their refresh
token. Tool bridges named `app-…` are kept for connected apps.

API: `GET /api/connectors`, `PUT /api/connectors/{id}/client`,
`POST /api/connectors/{id}/authorize`, `GET /api/connectors/callback`,
`POST /api/connectors/{id}/key`, `PUT /api/connectors/{id}/settings`,
`DELETE /api/connectors/{id}`.

## Voice (#535)

Hold **Hold to talk** above a bot's chat to speak to it, and let go to send.
The recording is turned into text by the speech provider, sent to the bot's
chat like a typed message, and the bot's reply comes back once its turn
ends. With **Speak replies** on, the reply is played back too.

Voice needs a speech provider, chosen in Settings → Voice, and the bar
names the one in use:

- **OpenAI** uses the OpenAI key saved in Settings → Providers
  (`gpt-4o-mini-transcribe` and `gpt-4o-mini-tts` by default).
- **OpenAI-compatible server** is any server with `/audio/transcriptions`
  and `/audio/speech`, such as one running on this machine, with an
  optional key of its own (`whisper-1` and `tts-1` by default).

With no provider set up, the bar says where to choose one. The host's
routes are `GET`/`PUT /api/speech`, `PUT /api/speech/transcribe?format=`,
`GET /api/speech/speak?text=` (MP3), and
`PUT /api/bots/{id}/voice?format=&speak=` for a spoken turn.
