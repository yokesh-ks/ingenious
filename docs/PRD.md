# Ingenious — Product Requirements Document

| | |
|---|---|
| **Status** | Draft v0.5 |
| **Owner** | yokesh-ks |
| **Last updated** | 2026-10-30 |

---

## 1. Summary

Ingenious is a web-native coding harness. Engineers open a project in the browser, give an AI coding agent a task, watch and steer its work live, review the changes, and commit them.

Ingenious ships as a **web UI launched with `npx`**. One command starts Ingenious on the user's machine and opens it in their browser — there is no desktop app or terminal UI to install. Every feature is delivered through the web interface, which keeps the product simple, accessible, and the same on macOS, Linux and Windows.

Ingenious is built in two stages:

1. **First release — Agent + Web UI**
   - **Agent** — the coding agent: it reads and edits code, runs commands in a sandbox, asks for approval when it should, and keeps a durable session history.
   - **Web UI** — a local server started by `npx` that runs the agent, and the browser interface that is the only way to use it: live session view, workspace panel, diff review and git actions.
2. **Later release — Board**
   - A kanban board where every task gets its own isolated workspace and runs in parallel with others, ending in a reviewed, merged pull request.

## 2. Problem

| Problem | Ingenious's answer |
|---|---|
| Terminal-only agents are hard to follow: long scrolling output, no overview of what changed | A browser view that shows every message, tool call, command and diff as it happens, with a changed-files panel |
| Desktop apps must be installed and differ per OS | Nothing to install beyond Node.js: `npx ingenious` and work in the browser, identical on every OS |
| Agents act without enough control or visibility | A sandbox by default, clear approval modes, and inline approval prompts |
| Reviewing and committing agent changes means jumping to other tools | Diff review and git actions in the same page as the session |
| *(Later)* Running several agents at once causes them to collide in one checkout | *(Board)* One isolated worktree per task |

## 3. Goals and non-goals

### Goals — first release
- **G1** A complete coding agent that can take a task from description to finished change on its own.
- **G2** A web UI that is the single place to run, watch, steer and review the agent.
- **G3** One-command launch (`npx ingenious`) that opens Ingenious in the browser.

### Goals — later releases
- **G4** A planning-to-merge workflow on a kanban board with parallel, isolated workspaces.
- **G5** An optional hosted team mode.

### Non-goals
- A desktop application. Ingenious is web-only.
- A terminal UI or editor extension as an alternative way to use Ingenious.
- Training or hosting our own models.
- Replacing the code editor.
- Version control systems other than git.

## 4. Users

| Persona | What they need from Ingenious |
|---|---|
| **Solo engineer** | Hand a coding task to an agent, follow its progress in the browser, and keep only the changes they like |
| **Reviewer** | See exactly what the agent did — commands, edits, reasoning — before accepting it |
| **CI / automation** | Headless runs triggered from scripts or pipelines with machine-readable results |
| *(Later)* **Team** | A shared board and visibility of agent work across members |

## 5. Core workflow (first release)

```mermaid
flowchart LR
    A[npx ingenious] --> B[Open a project folder]
    B --> C[Start a session<br/>describe the task]
    C --> D[Agent works<br/>live view, approvals, steering]
    D --> E[Review changed files<br/>and diffs]
    E -- ask for changes --> D
    E -- accept --> F[Commit / push<br/>optionally open a PR]
```

1. The user runs `npx ingenious`; the browser opens on the Ingenious home page.
2. They pick a project folder (a git repository) or a recent project.
3. They start a session and describe the task, optionally attaching images.
4. The agent works. The user watches live, answers approval prompts, or steers it mid-turn.
5. The changed-files panel shows every file the agent touched with its diff. The user comments or asks for changes in the chat.
6. The user accepts: they ask the agent in the chat to commit, push, and optionally open a pull request. Or they discard the changes.

---

## 6. Features

Priority: **P0** = first release (MVP), **P1** = v1.0, **P2** = later.

### 6.1 Agent

The agent that does the coding work. It runs on the local server, talks to a language model, and acts on the project through a fixed set of tools.

#### Agent loop — P0
The agent works in turns: it sends the conversation to the model, streams the reply, runs any tools the model asks for, feeds the results back, and repeats until the task is finished. Users can **interrupt** a turn at any point or **steer** it by sending a message while it is running; the agent picks the message up at its next step instead of starting over.

#### Built-in tools — P0
| Tool | What it does |
|---|---|
| **`bash`** | Runs a shell command with a short description of its purpose, and returns output and exit code |
| **`read`** | Reads a text file and returns numbered lines, from an optional start line up to a line limit |
| **`write`** | Creates a file or replaces its whole content; the change shows up as a diff |
| **`edit`** | Replaces exact text in an existing file; the change shows up as a diff |
| **`glob`** | Finds files whose paths match a pattern |
| **`grep`** | Searches file contents with a regular expression and returns matching lines with line numbers |
| **`web_fetch`** | Fetches a web page and returns it as text |
| **`todo_write`** | Records and updates the agent's task list for multi-step work |
| **`ask_user_question`** | Asks the user a question and waits for the answer |

The model can call several tools in one reply; the agent runs them and returns every result before the next request. Each result keeps structured details beside its text, such as the line numbers and total line count of a read, so the UI can present it.

#### Sandbox — P0
Every command the agent runs is confined by an operating-system sandbox on macOS, Linux and Windows. By default the agent can write only inside the project folder (a chat's scratch folder, for a chat, except its read-only `reference/` folder) and has no network access; projects can widen this (for example, allow network for package installs). The current sandbox and writable folders are always visible in the UI.

#### Approval modes — P0
Users choose how much the agent may do without asking:
- **Ask** — approve every edit and command.
- **Auto-edit** — edits apply freely; commands need approval.
- **Full-auto** — everything runs inside the sandbox without prompts.

Approval prompts appear inline in the chat and can be answered "once" or "always for this command".

#### Project instructions (`AGENTS.md`) — P0
Each repository can hold an `AGENTS.md` file (and nested ones in subfolders) describing conventions, commands and do's and don'ts. The agent loads them automatically. `/init` generates a first version by inspecting the repository.

#### Models and reasoning effort — P0
Users pick the model provider, the model and the reasoning effort per session, and can change them from the composer between turns; the next message uses the new choice. The MVP ships Anthropic, DeepSeek, Google, NVIDIA, OpenAI, OpenRouter and Vercel AI Gateway, and the user can add a custom provider by its base URL and API protocol (OpenAI Chat Completions, OpenAI Responses or Anthropic Messages). Providers plug in through adapters, so new providers can be added without changing the agent.

#### Model details — P0
When picking a model, the user sees its context limit and its input and output prices per million tokens. An Advanced section adds its maximum output, its cache read and write prices, and whether it supports tools, images and reasoning effort. These figures come from a catalog that ships with Ingenious, from the provider's own model list where it reports them, and from values the user enters for a custom provider's models; the user's values take priority. Each figure shows its source and date, and a figure Ingenious does not know shows as "Unknown", never as zero or free. Ingenious does not download a catalog in the background.

#### Sessions and resume — P0
Every session is recorded as an append-only log of messages, tool calls and results. Sessions survive server restarts and can be resumed, forked, or replayed for debugging. Each entry records when it happened, and each model request records where it starts and ends, when its first token arrived and the token usage the provider reported, so a session can be measured after the fact. The session row's menu and the composer's `/export` command export a session's transcript as JSON: its messages, tool calls and their results in order, including a session that is still running. The user can undo their last message, with the Undo action under it or the composer's `/undo` command: the message and the agent's reply to it leave the conversation, and the next turn starts from what came before it. A message the agent already acted on, by calling a tool that changes files or runs commands, cannot be undone, nor can one a compaction has summarised, and the action says why.

#### Context management — P1
When a long session approaches the model's context limit, older parts are summarized automatically so the agent can keep working without losing the thread. The user can also compact a session on demand with `/compact` in the composer. The summary is recorded in the session log, so it survives a server restart, and the session carries on from it. A session whose model has no known context limit is never compacted automatically, and the session says so.

#### Image input — P1
Screenshots, mockups and diagrams can be attached to a prompt; the agent uses them as context (for example, "make the page look like this"). An image is attached with the composer's attach button, by dragging it onto the composer or by pasting it, and shows as a removable thumbnail until the message is sent. PNG, JPEG, GIF and WebP images of up to 5 MB each, at most ten a message, are sent; an image that is too large, in another format, or sent to a model known not to read images is refused with a message saying why before anything is sent. The session log names every attached image.

#### Headless mode (`ingenious exec`) — P1
Runs a task without the UI, for scripts and CI pipelines only — it is an automation entry point, not an alternative interface for people. It prints progress, exits with a meaningful code, and can emit a JSON result describing what was changed.

#### MCP tools — P1
Users connect Model Context Protocol servers (local or remote) to give the agent extra tools — databases, issue trackers, documentation. An MCP page in settings adds servers, handles sign-in, and lists available tools. A server's tools are offered from the agent's next request; a server that fails to start is reported on that page, and sessions keep working without it.

#### Subagents — P1
The agent can hand focused jobs (research a module, write tests, investigate a failure) to helper agents that run in parallel and report back, keeping the main session focused. Each helper's tool calls and results are recorded in the session log under the turn that asked for it, the session view names which helper produced each result, and the log can hide helpers' records.

#### Code review command (`/review`) — P1
Reviews uncommitted changes, a commit, or a whole branch and returns prioritized findings without changing any files.

#### Skills — P1
**Skills** are reusable instruction packs the agent loads when relevant (e.g. "release process"). A skill is a folder whose `SKILL.md` gives its name, a description and its instructions. Skills live in the user's skills folder (`~/.agents/skills/`), available to every chat and project and shared with other agents that read that folder, in a project's `.agents/skills/`, and among the skills that ship with Ingenious; a project skill wins over a user skill of the same name. The built-in slide-deck skill writes a `.pptx` from an outline, with speaker notes, using a script run in the sandbox; the agent presents the deck as a result file that opens in the file tab, and a missing script runtime is reported with how to install it. Only each skill's name and description sit in the agent's context until a task matches one; the agent then loads that skill's instructions, and the session log names the skill it loaded. The user can also run a skill by name from the composer as a slash command: its instructions go with the next message. A Skills page in Settings lists the installed skills with their source (user, project or built-in), turns each on or off, opens its files with the file tab's viewers, and deletes one after confirmation; a built-in skill cannot be deleted, and a skill turned off is neither loaded nor offered in the composer. When the user asks, the agent turns the session's work into a skill: it drafts the `SKILL.md` and any scripts and shows them as a diff, and nothing is saved until the user approves, whatever the approval mode; the user chooses whether it goes to their skills folder or the project's. While using a skill, the agent can propose a change to it the same way, shown as a diff under "Update skill <name>"; approving saves the change as a new version, and declining leaves the skill unchanged. Every saved change is kept as a version, outside the skill's own folder so other agents do not read it. The Skills page lists a skill's versions with the date and the session that saved each, compares two of them as a diff, and restores an earlier one, which is saved as a new version so no version is lost.

#### Browser — P1
The agent opens pages in a browser, reads each as its headings, text and numbered controls, and clicks and types by control number; page content is untrusted. The agent's own browser is a headless Chrome, Edge or Chromium already installed on the user's machine, driven over the Chrome DevTools Protocol with a fresh profile per session. A model known to read images can also take a screenshot of the visible page or the whole page; the image reaches the model with the tool result and shows in the tool row, and other models are not offered the tool. With no browser found, the tool result and the UI say how to install one. The user watches the browser live in the workspace panel's Browser tab. **Use my browser** is opt-in and off by default: turned on for one session from its sandbox settings, which warn that the agent then acts with the user's sign-ins, the agent works in a new tab of the user's running Chrome or Edge instead. Each new tab needs the user's approval, in every approval mode, and shows a banner while the agent controls it; the agent cannot list, read or act on any tab it did not open.

#### Hooks — P2
**Hooks** run user scripts before or after tool calls (e.g. format after every edit, block certain commands). Hooks are the user's own files, and they run for helper agents' calls too. A hook script runs under the same sandbox rules as the agent's commands. A file a hook changes after an edit shows in the session as part of that edit. A hook that blocks a call stops it and tells the agent why, and a hook that fails is reported beside the tool's result without stopping the turn.

#### Cloud tasks — P2
Send a task to a remote Ingenious environment, close the laptop, and apply the finished result to the local repository later.

### 6.2 Web UI

How Ingenious is delivered and used: a local server that owns the agent and projects, and the browser interface that connects to it.

#### `npx` launch — P0
`npx ingenious` downloads the package, starts the server on a free local port and opens the web UI in the default browser. Flags cover the port, host binding and whether to open the browser. Running the same command again updates to the latest version. The only prerequisites are Node.js and git.

#### Host server — P0
A single server process runs the agent and exposes it over HTTP and WebSocket to the web UI. It binds to `localhost` by default. Because state lives in the server, closing the browser tab does not stop a running agent; reopening the page reconnects to it, and several tabs can view the same session.

#### App navigation — P0
A global icon rail on the far left of every page holds the app's sections: Work, Artifacts, Scheduled, Plugins, Sites, Code Review and Settings. A slim top bar above it holds the Ingenious name and the theme toggle. Work opens the projects area and is the only section with the project sidebar, whose Code / Chat toggle switches it between the project list and the Chat list (see Chats); Settings has its own sidebar of settings pages. Scheduled opens the Scheduled chats page. Artifacts, Plugins, Sites and Code Review each open a "coming soon" placeholder page for now, and listing them here does not commit to any feature behind them.

#### Projects and session list — P0
The Work section's sidebar lists recent projects, with the main area empty until one is chosen. An icon in the sidebar's Projects header opens the operating system's folder dialog, titled "Select Project Directory", to open another folder from disk. Each project expands in that sidebar to list its sessions (title and status) so the user can switch between them or resume old ones. A project's first session starts when it is opened with none. Each project row has an icon that starts a new session and a menu to rename the project (its name in Ingenious only), show its folder in the system file manager, or delete the workspace. Deleting asks for confirmation, is refused while one of its sessions is running, and removes the project and its session history from Ingenious without touching the folder on disk. Each session row has icons to pin and archive it and a menu to pin it, rename it, fork it, copy its id, open the project folder in the system file manager, VS Code or a terminal, or archive it. Pinned sessions stay at the top of the project's list. Forking starts a new session with a copy of the conversation so far, the same model and the same approval mode. Archiving hides a session under the project's Archived group, from where it can be restored; a running session can be neither forked nor archived. From the composer, `/search` or Ctrl+P (⌘P on a Mac) opens one search over the open project's files and the user's sessions and chats: choosing a file inserts its path into the message, and choosing a session opens it. It lists a limited number of matches of each kind, so it stays quick with many files and sessions. The project menu can also start a session in its own git worktree, on a new branch and outside the project's folder, so its edits never touch the working copy (see Board, Isolated workspaces); the session shows the worktree's folder, can show it in the system file manager, and once done its worktree can be removed while its branch keeps the commits.

#### Chats — P1
A chat is a session with no project, for questions, planning, documents and one-off scripts that belong in no repository. A toggle at the top of the Work sidebar switches between Code (the project list) and Chat (the Chat list) and remembers the choice. The Chat list's new-chat icon starts a chat, whose agent works in a scratch folder Ingenious creates for it in Ingenious's own data folder; that folder is the agent's only writable folder, and the session's sandbox indicator shows it. In a chat, the workspace panel's files and terminal open in the scratch folder, so the agent's documents open in the file viewers; a chat has no git status, Changes entry or git actions, and loads no `AGENTS.md`. Each chat row can be pinned, renamed, archived or deleted like a session; pinned chats stay at the top, and archiving hides a chat under the Chat list's Archived group, from where it can be restored. Deleting a chat asks for confirmation, is refused while the chat runs, and removes its scratch folder. Move to project, in a chat row's menu, asks for a parent folder and a name for a folder that does not exist yet; the scratch folder moves there, becomes a git repository and opens as a project whose session is the chat, its history kept. It is refused while the chat runs. A chat's agent can present its result files: each one, which must lie inside the scratch folder, shows as a card with its name and type icon under the agent's reply, and choosing a card opens the file's tab. A chat's composer has a quick-answer toggle, off by default: with it on, the next message goes to the model with no tools, for a fast reply with no tool calls, and the toggle turns itself off once the message is sent.

Chat folders group chats under shared instructions, for recurring kinds of work such as a client, a course or a market. The Chat list has a new-folder action; a folder has a name and an instruction text, and its own new-chat icon. Every chat started in a folder begins with the folder's instruction in its system prompt, and editing the instruction affects only chats started afterwards. A folder can also hold reference files, added and removed in its dialog; each new chat in it gets copies of them in a `reference/` folder of its scratch folder, which the agent can read but not change, and changing the folder's files affects only chats started afterwards. A chat's menu moves it into a folder or out of one ("No folder"); moving only groups the chat, and it keeps the instruction and reference files it started with.

#### Scheduled chats — P1
The rail's Scheduled section lists schedules, so recurring work does not need the prompt retyped. A schedule has a name, a prompt, a repeat rule (hourly, daily, weekly, or a standard five-field cron expression in the user's local time zone), a model and an optional chat folder, and the page shows each schedule's next run time. At each due time Ingenious starts a new chat in Full-auto approval mode inside the sandbox and sends the prompt: nobody is there to approve, so the sandbox, not prompts, is the guard. A schedule runs one run at a time; a run that falls due while the previous one is still going is skipped and recorded as skipped. Each schedule keeps a history of its runs with their status, duration, a link to the run's chat and the result files the run presented. A run that falls due while Ingenious is not running starts once when Ingenious next starts, however many times were missed, and the history says it ran late, with the time it was due; a paused schedule does not catch up. Schedules can be paused, resumed, run now, edited and deleted: Resume computes the next run from now, Run now is refused while a run is going, and deleting asks for confirmation and keeps the chats its runs created. Schedules do not run while Ingenious is stopped.

#### Chats — P1
A chat is a session with no project, for questions, planning, documents and one-off scripts that belong in no repository. A toggle at the top of the Work sidebar switches between Code (the project list) and Chat (the Chat list) and remembers the choice. The Chat list's new-chat icon starts a chat, whose agent works in a scratch folder Ingenious creates for it in Ingenious's own data folder; that folder is the agent's only writable folder, and the session's sandbox indicator shows it. In a chat, the workspace panel's files and terminal open in the scratch folder, so the agent's documents open in the file viewers; a chat has no git status, Changes entry or git actions, and loads no `AGENTS.md`. Each chat row can be pinned, renamed, archived or deleted like a session; pinned chats stay at the top, and archiving hides a chat under the Chat list's Archived group, from where it can be restored. Deleting a chat asks for confirmation, is refused while the chat runs, and removes its scratch folder. Move to project, in a chat row's menu, asks for a parent folder and a name for a folder that does not exist yet; the scratch folder moves there, becomes a git repository and opens as a project whose session is the chat, its history kept. It is refused while the chat runs. A chat's agent can present its result files: each one, which must lie inside the scratch folder, shows as a card with its name and type icon under the agent's reply, and choosing a card opens the file's tab. A chat's composer has a quick-answer toggle, off by default: with it on, the next message goes to the model with no tools, for a fast reply with no tool calls, and the toggle turns itself off once the message is sent.

Chat folders group chats under shared instructions, for recurring kinds of work such as a client, a course or a market. The Chat list has a new-folder action; a folder has a name and an instruction text, and its own new-chat icon. Every chat started in a folder begins with the folder's instruction in its system prompt, and editing the instruction affects only chats started afterwards. A folder can also hold reference files, added and removed in its dialog; each new chat in it gets copies of them in a `reference/` folder of its scratch folder, which the agent can read but not change, and changing the folder's files affects only chats started afterwards. A chat's menu moves it into a folder or out of one ("No folder"); moving only groups the chat, and it keeps the instruction and reference files it started with.

#### Scheduled chats — P1
The rail's Scheduled section lists schedules, so recurring work does not need the prompt retyped. A schedule has a name, a prompt, a repeat rule (hourly, daily, weekly, or a standard five-field cron expression in the user's local time zone), a model and an optional chat folder, and the page shows each schedule's next run time. At each due time Ingenious starts a new chat in Full-auto approval mode inside the sandbox and sends the prompt: nobody is there to approve, so the sandbox, not prompts, is the guard. A schedule runs one run at a time; a run that falls due while the previous one is still going is skipped and recorded as skipped. Each schedule keeps a history of its runs with their status, duration, a link to the run's chat and the result files the run presented. A run that falls due while Ingenious is not running starts once when Ingenious next starts, however many times were missed, and the history says it ran late, with the time it was due; a paused schedule does not catch up. Schedules can be paused, resumed, run now, edited and deleted: Resume computes the next run from now, Run now is refused while a run is going, and deleting asks for confirmation and keeps the chats its runs created. Schedules do not run while Ingenious is stopped.

#### Live session view — P0
The agent's work streams into the browser as it happens: messages (rendered markdown and code), each tool call with its input and output, command output as it prints, and diffs as files change. Long sessions stay fast, and a dropped connection reconnects without losing or duplicating output.

Each turn has a status row: while running it shows the elapsed time; once finished it reads "Completed in", "Failed" or "Stopped", after a title that names the kinds of work the turn did, most frequent first, such as "Ran commands and read files", or "Analysis completed" when it called no tool. A turn that completed normally folds its work under that row, leaving the user's message and every reply visible; a failed or stopped turn stays open. Within a turn, the model's reasoning, tool calls and injected context form groups, and each reply ends a group. An open turn shows one row per item: the tool's name and a short detail (a command's description, a file name as a link that opens the file in the workspace panel), or the first line of a reasoning block. Each row opens on its own: a command shows its folder, command, output and a copy button; a read shows the file's lines with line numbers, syntax highlighting, wrap and copy, showing only the first and last four lines of a long file until expanded; reasoning shows its full text. Every tool row has an Inspect action that opens the call in the Trajectory view. A failed turn shows a red row with the error and its code. Under each reply are copy, rating and share actions and the turn's token usage. Below the composer, a line shows the session's turns and steps, output speed, total tokens, cache hit rate and how much of the model's context window is in use.

#### Composer — P0
A row above the box shows the open project at the left, with a menu to move to a recent project, and the current branch and status at the right. The message box is for prompts, with slash commands (`/init`, `/model`, `/review`…), file mentions (`@path` with autocomplete), and a stop button while the agent is running. Typing `/` opens a palette of the commands; one that does not apply to the session, such as a command that would start a turn while one is running, is dimmed and cannot be chosen, and choosing a command runs it rather than sending its text to the agent as a message. The palette also lists the session's skills that are turned on, with their descriptions; choosing one runs it with the next message (see Skills). Inside the box, the session's approval mode sits at the left and its model and reasoning effort at the right, next to the send button. When the project defines agents (see Plugin architecture), a menu beside the approval mode lists them, with the default agent and any agent file that could not be read; choosing one makes the session act as it from the next request, with its instructions and only the tools it names, and each turn names the agent it ran as. An agent that names a tool the session does not have is refused with a message naming the tool. Messages sent during a turn steer the agent.

#### Approvals in the UI — P0
Approval requests appear as cards in the session with the exact command or edit, and Approve / Deny / Always-allow actions. The current approval mode is shown in the composer and can be changed there. A warning appears above the chat only when commands are not sandboxed.

#### Workspace panel — P0
A panel next to the chat, opened and closed from the session header. It starts collapsed. Opened, it shows a Start page with entries for Workspace files, Code review and changes, New terminal, Preview, Browser and Session log. Choosing an entry opens it as a tab in the Start page's place, each tab has its own close button and a menu to close it, the other tabs or those to its right, a new-tab button brings the Start page back, and closing the panel's last tab collapses the panel, which reopens on the Start page. The panel can be split into two side-by-side panes, each with its own tabs and file tree; tabs can be dragged to reorder them, move them between panes or split a pane, or dragged clear of the panel to float over the page, where they can be moved, resized and sent back. It can also be made fullscreen or collapsed. Each session remembers its panel across reloads, and terminals reconnect to their running shells.
- **File tab:** the file's full path, with a choice of how to show it (rendered Markdown, code with line numbers, plain text, an image or PDF with zoom, an HTML page running in a sandbox, a spreadsheet for Excel, CSV and TSV files, or a PDF conversion of a Word or PowerPoint file, which warns of fonts this computer lacks), a reload button, automatic refresh when the file changes, an action to open it in any installed app that handles its type or show it in the file manager, and a toggle for the project file tree beside it. Opening a file that already has a tab selects that tab.
- **Workspace files:** the project's folder and its file tree, listed one folder at a time; choosing a file opens its file tab.
- **Changes:** the changed files and their diffs (see below).
- **Terminal:** an interactive terminal in the project folder, choosing among the installed shells and remembering the choice. Its tab is named after the shell and can be renamed by double-clicking it.
- **Preview:** a web app one of the session's commands started, shown from its port through the Ingenious server on `localhost` only, with an address bar for the port, a reload button and an action to open it in a new browser tab. Only ports the session's own commands opened are shown. After starting a web server, the agent can open this tab on its port itself (the `preview_open` tool); a port with nothing listening is a tool error, and the tool's row in the chat links to the tab.
- **Browser:** the agent's browser, streamed live as it works, with its address in a read-only address bar. It opens when the agent first uses the browser; closing it stops only the stream, not the agent or its browser. Take control lets the user sign in or pass a check on the page: the agent's browser tools wait, the user's clicks and keys go to the page, and Hand back resumes the agent from the page as the user left it. The session log records both.
- **Session log:** the session's recorded events, as a raw list grouped by turn and step or as the chat's own parts (messages, each turn's process, each step's reasoning and response, and its tool calls in a group). Each record shows its index, type, turn and step, time and data; types can be filtered, groups folded and older records loaded. Selecting a record shows its raw data and marks its place in the chat, and an element picked in the chat selects its record.

#### Changed files and diff review — P0
A panel listing every file changed in the session, with unified or side-by-side diffs. The user can revert a single file or all changes, or select lines and send a comment about them to the agent.

#### Git actions — P0
The row above the composer shows the current branch and status. The chat window has no buttons for git changes: the user asks the agent in the chat to create a branch, commit or push.

#### Settings — P0
Appearance (light, dark or following the system), model providers and API keys, default model and effort, default approval mode and sandbox rules, the GitHub connection, a Projects page and a Skills page (see Skills), each on its own page. The Projects page lists every project the user has opened with its path and when it was last opened, opens a project from its row, and marks a project whose folder is no longer on disk instead of hiding it. A Server page names the server's version, the folder its data lives in and the address the web UI is connected to, and opens without any session or provider set up. For each provider the user can change the base URL and choose which models to offer, including from the list the provider reports. For a custom provider's models, the user can enter the details Ingenious cannot look up. Each connected provider shows whether its key is good: green after a successful save or a passing key test, red after a failed test. Showing this makes no request to the provider. No provider is configured by default: a session cannot start until the user configures at least one, and the agent makes no model call before then. A key set through the provider's environment variable counts as configured.

#### Typed API — P0
All data exchanged between server and browser is defined once in the backend and generated as TypeScript types for the frontend. CI fails if they drift apart.

#### Onboarding — P1
A first-run guide: check prerequisites, add a model provider, open a project, run a first task. It names what is still missing before the first task, adds a provider key and opens a project without leaving the page, and once dismissed does not come back on its own.

#### Trajectory view — P1
The session page has three tabs: Chat (the live session view, shown by default), Trajectory and Statistics. Trajectory lists everything that happened in the session as a ledger grouped by turn and step: user messages, model replies, tool calls and their results. Each row shows its kind, a preview, its duration and its token usage. Turns and tool calls can each be folded, and a search box filters the rows. A timeline above the ledger draws each row as a bar from its start to its end, with a model reply split into the wait for its first token and its generation. Dragging across the timeline dims the ledger rows outside that range and scrolls to the rows inside it, and the timeline can be zoomed and panned. Selecting a row opens an inspector beside the ledger with tabs for a Summary, the Payload (the call's arguments), the Result (the structured value and the exact text the model received), the tool's Schema, and Timing (start time and duration), plus a link to the reply that made the call. Long sessions open at their latest rows and load older ones on demand. While the agent runs, the ledger follows new rows until the user scrolls up.

#### Session usage and cost — P0
The session view shows the tokens the session has used so far, as reported by the provider, and its estimated cost based on the model's prices. The cost is labelled as an estimate; when a price is unknown, only the tokens are shown. Usage is saved with the session and survives a server restart.

#### Session statistics — P1
The Statistics tab shows one row per turn, which expands into one row per step. Each row shows what started the turn, the tools the step called, context size, output tokens, cache hit rate, time to first token, model time, tool time, output speed and total time, with a bar that splits the total into waiting, generation, tool time and the rest. A totals row covers the whole session even when only part of its history is loaded. Switches show the change in context size since the previous step and choose whether a turn's context is its last step's or the sum of its steps. A figure whose inputs were not recorded shows a dash with the reason instead of an estimate.

#### Pull requests — P1
Open a pull request from the session with a generated title and summary, and see its status.

#### Agent presets — P1
Named combinations of model, effort, approval mode and extra instructions, chosen when starting a session.

#### Browser notifications — P1
Notifications when the agent needs approval, finishes, or fails, so users can work in other tabs.

#### Plugin architecture — P1
Core capabilities — models, tools, sessions, file system, shell — are defined as interfaces with swappable implementations. New model providers, tools or sandbox backends are added as plugins without touching the core. A plugin tool appears in the agent's tool list, needs approval like a built-in tool and runs inside the same sandbox; a plugin that fails to load leaves the agent working with its built-in tools. A model provider added as a plugin has its models appear in the model catalogue, and the providers already there keep working unchanged. MCP servers and plugins can be reloaded from Settings without restarting the server: a changed one is used from the agent's next request, and one that fails to reload is reported while its previous version stays in use. A project can define its own agents, each a Markdown file in the project's `.agents/agents/` that gives the agent's name, a description, the tools it may use and its instructions, so an agent travels with the repository; opening the project finds its agents, and a file that cannot be read as an agent is reported with the reason.

#### Open in editor — P1
A button that opens the project or a file in the user's own editor, for when they want to change something by hand.

#### Session sharing — P2
Share a read-only live link to a session so a teammate can watch an agent work. The link shows the session's history and live events without the controls that would change it, cannot send a message or answer an approval, and can be revoked, which closes it for anyone watching.

#### Remote execution — P2
Run a project on another machine (over SSH) or in a container instead of locally, with the same UI. A session that ran on another machine keeps a copy of its log here and can be resumed on this machine with the same history.

#### Languages — P2
The UI can be translated; English first.

### 6.3 Board (later release)

A kanban workflow added after the Agent and Web UI are stable. It builds on the same agent, sessions and UI. Priorities here apply within the Board release.

| Feature | Description | Priority in Board release |
|---|---|---|
| **Tasks and board** | Tasks with title, description and attachments on a board with columns Backlog, In Progress, In Review, Done, Cancelled; drag-and-drop and filters | Must |
| **Isolated workspaces** | Starting a task creates a git worktree on its own branch, so tasks don't collide with each other or the user's checkout; cleaned up automatically | Must |
| **Parallel tasks** | Several tasks run at once, each with its own agent session, terminal and dev server | Must |
| **Review and merge** | A task's changes are reviewed in the existing diff view; approval opens and can merge a PR | Must |
| **Multiple attempts** | Retry a task with a different model or effort and compare attempts | Should |
| **Subtasks** | Break a task into subtasks manually or by asking the agent | Should |
| **Built-in browser preview** | Embedded preview of the task's dev server with element inspection and device sizes | Should |
| **Pluggable agents** | Drive a workspace with a third-party command-line coding agent through an adapter | Could |
| **Task API (MCP)** | A built-in MCP server so agents can read, create and update tasks | Could |
| **Teams and cloud** | Organizations, members, sign-in, shared boards syncing in real time | Later |
| **More git hosts** | GitLab and Azure Repos in addition to GitHub | Later |

---

## 7. Non-functional requirements

| Area | Requirement |
|---|---|
| **Install** | `npx ingenious` starts the server and opens the browser in under 30 s on a warm cache; nothing else to install besides Node.js and git |
| **Browsers** | Latest two versions of Chrome, Edge, Firefox and Safari; usable on tablet and phone screens |
| **Performance** | Streamed output appears in the UI < 200 ms after the model emits it; a session with thousands of steps scrolls smoothly; the Browser tab shows a page change within 500 ms |
| **Security** | Server listens on `localhost` only unless the user opts in; agent commands run sandboxed; secrets never reach the browser; API keys stored encrypted; destructive git operations require confirmation; the agent works in the user's own browser only when they turn it on, in tabs they approve |
| **Reliability** | Sessions resume after a server restart; the browser reconnects without losing output |
| **Privacy** | All data stays on the user's machine; telemetry is opt-in |
| **Platforms** | macOS, Linux, Windows (WSL acceptable for MVP) |
| **Quality** | Unit and integration tests per module, browser end-to-end tests for core flows, type-drift checks in CI |

## 8. Architecture (first release)

```mermaid
graph TB
    NPX[npx ingenious] -->|starts| API
    NPX -->|opens| Web
    Web[Web UI in the browser<br/>React + TypeScript]
    subgraph Host["Local server (Rust)"]
        API[REST + WebSocket API]
        Proj[Project & session service]
        Agent[Agent<br/>loop, tools, sandbox]
        Git[Git / GitHub service]
        Ev[Event service<br/>live updates]
    end
    DB[(SQLite)]
    Log[(Session logs)]
    LLM[Model providers]

    Web --> API
    API --> Proj & Agent & Git & Ev
    Agent --> LLM
    Agent --> Log
    Proj & Ev --> DB
```

- **Backend:** Rust, with modules `server`, `agent`, `services`, `git`, `db`, `api-types`, `utils`. The server binary is `ingenious-server` and the default database is `ingenious.db`. The Board release adds a `board` service and a worktree manager.
- **Frontend:** React and TypeScript single-page app, served by the local server.
- **Distribution:** one npm package (`ingenious`) that bundles prebuilt server binaries for macOS, Linux and Windows plus the built web UI. The `npx` entry script picks the right binary, starts it and opens the browser. No desktop app is built or shipped.

## 9. Release plan

| Phase | Scope | Exit criteria |
|---|---|---|
| **0 — Foundation** | Backend workspace, `npx` launcher, Agent running one session, web chat streaming it | `npx ingenious` opens the browser, and a prompt there edits a file and the diff appears |
| **1 — MVP** | All P0 features (Agent + Web UI) | A user completes a real coding task end to end — prompt, approvals, review, commit, push — without leaving the browser |
| **2 — v1.0** | All P1 features | The team uses Ingenious daily to build Ingenious |
| **3 — Board** | Section 6.3 | Several tasks run in parallel in isolated worktrees and end as merged PRs |
| **4 — Cloud** | P2 features and team mode | A team shares projects and boards across machines |

## 10. Success metrics (first release)

| Metric | Target |
|---|---|
| Sessions whose changes the user commits | ≥ 60% |
| Time from `npx ingenious` to first agent response for a new user | < 5 minutes |
| Sessions interrupted by a UI or connection error | < 1% |
| Weekly active users returning the following week | Tracked; trending up each release |

## 11. Risks and open questions

| # | Item | Mitigation / notes |
|---|---|---|
| R1 | Sandboxing on Windows | WSL for MVP |
| R2 | Agent changes that look right but don't work | The terminal in every session makes it quick to run tests before committing |
| R3 | Exposing the server beyond `localhost` by mistake | Off by default; explicit flag plus an access token when enabled |
| R4 | The agent acting with the user's sign-ins in their own browser | Use my browser is off by default and set per session; each tab needs approval and shows a banner; other tabs are out of the agent's reach |
| Q1 | Final name for the headless command (`ingenious exec`) | Settled: `ingenious exec`. |
| Q3 | Hosted offering: Ingenious Clan-hosted, self-host only, or both | |

## 12. Glossary

| Term | Meaning |
|---|---|
| **Project** | A git repository opened in Ingenious |
| **Session** | One conversation with the agent in a project, with its full history of messages, tool calls and changes |
| **Turn** | One round of the agent working in response to a message |
| **Step** | One model request within a turn, plus the tool calls it makes |
| **Approval mode** | How much the agent may do without asking the user |
| **Agent preset** | A named set of model, effort, approval mode and instructions |
| **Task** *(Board)* | A unit of work on the board |
| **Workspace** *(Board)* | An isolated git worktree and branch created for a task |
