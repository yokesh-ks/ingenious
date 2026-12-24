// Generated from server/crates/api-types. Do not edit by hand;
// run scripts/gen-web-types.sh from the repository root.

export type JsonValue = number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null;

export type Project = { id: string, name: string, path: string, last_opened_at: number, 
/**
 * True when the project's folder is no longer on disk.
 */
missing: boolean, 
/**
 * True when the user allows network access in this project's sandbox
 * (PRD §6.1 Sandbox).
 */
allow_network: boolean, };

export type ApprovalMode = "ask" | "auto_edit" | "full_auto";

export type SetApprovalModeRequest = { mode: ApprovalMode, };

export type WorkMode = "plan" | "build";

export type SetWorkModeRequest = { mode: WorkMode, };

export type SearchMode = "speed" | "balanced" | "quality";

export type SearchSource = "web" | "discussions" | "academic";

export type SearchSettings = { mode: SearchMode, 
/**
 * The sources its searches use; empty for the search instance's own
 * choice (issue #466).
 */
sources: Array<SearchSource>, 
/**
 * When not empty, only results on these sites and their subdomains
 * are kept.
 */
domains: Array<string>, };

export type ChatDocument = { name: string, 
/**
 * 0 for a file without pages, such as a text file.
 */
pages: number, 
/**
 * How many passages its text was split into.
 */
passages: number, added_at: bigint, };

export type Checkpoint = { 
/**
 * Its place among the session's checkpoints, from 1.
 */
number: number, 
/**
 * The git ref that holds it.
 */
ref_name: string, 
/**
 * The snapshot commit.
 */
commit: string, 
/**
 * What it was taken for.
 */
label: string, 
/**
 * When it was taken, in milliseconds since the Unix epoch.
 */
created_at: bigint, 
/**
 * Kept whatever the retention setting says (#506).
 */
pinned: boolean, };

export type CreateCheckpointRequest = { 
/**
 * What the checkpoint is for; "Checkpoint" when left out.
 */
label: string | null, };

export type CheckpointChange = { 
/**
 * `/`-separated, relative to the folder.
 */
path: string, 
/**
 * `added`, `modified` or `deleted` since the checkpoint.
 */
change: string, 
/**
 * Unified diff from the checkpoint to now; empty for a file git cannot
 * show as text.
 */
diff: string, additions: number, deletions: number, };

export type RestoreCheckpointRequest = { confirm: boolean, };

export type SandboxPolicyRequest = { network: boolean, 
/**
 * Turns Use my browser on or off (PRD §6.1 Browser); left out, it
 * stays as it is.
 */
use_my_browser?: boolean, };

export type SetProjectNetworkRequest = { allow: boolean, };

export type ProjectRemote = { 
/**
 * `user@host` or `user@host:port` to reach the machine over SSH, or
 * the `http://` or `https://` address of an Ingenious server.
 */
target: string, 
/**
 * The port the Ingenious server listens on, on that machine; used
 * over SSH only.
 */
server_port: number, 
/**
 * The project's folder on that machine.
 */
path: string, };

export type RemoteCheck = { reachable: boolean, 
/**
 * Why it cannot be reached; `None` when it can.
 */
error: string | null, };

export type RemoteSession = { 
/**
 * The machine, as the project's remote names it.
 */
target: string, 
/**
 * The session's id on that machine's server.
 */
remote_session_id: string, };

export type SessionShare = { token: string, 
/**
 * Milliseconds since the Unix epoch.
 */
created_at: number, };

export type InboxKind = "approval_requested" | "agent_question" | "run_finished" | "run_failed" | "review_completed" | "scan_completed" | "routine_delivered" | "usage_alert" | "capture";

export type InboxEvent = { id: string, kind: InboxKind, title: string, 
/**
 * The app path it opens, such as `/repositories/p1/sessions/s1`.
 */
link: string | null, session_id: string | null, 
/**
 * The approval card or question to answer, for those kinds.
 */
call_id: string | null, read: boolean, 
/**
 * Milliseconds since the Unix epoch.
 */
created_at: number, };

export type InterfacePreferences = { 
/**
 * The chosen language as a BCP 47 code, such as `ta` or `zh-Hans`;
 * absent until someone picks one, when each surface follows its
 * system language.
 */
language?: string, };

export type SharedSession = { title: string, 
/**
 * The project's name; `None` for a chat.
 */
project_name: string | null, 
/**
 * True while the agent is working in the session.
 */
running: boolean, };

export type ReplyRating = "up" | "down";

export type TurnRating = { turn: number, rating: ReplyRating, };

export type SetRatingRequest = { rating: ReplyRating | null, };

export type ReasoningEffort = "low" | "medium" | "high" | "xhigh" | "max";

export type SessionModel = { provider: string, model: string, effort: ReasoningEffort, };

export type SetSessionModelRequest = { model: SessionModel, };

export type Artifact = { id: string, title: string, 
/**
 * The current version.
 */
version: number, 
/**
 * The session that published it last.
 */
session_id: string, 
/**
 * Where the page is served: `/a/<id>`.
 */
url: string, kind: ArtifactKind, created_at: number, updated_at: number, 
/**
 * When the user last opened it.
 */
opened_at: number | null, 
/**
 * Whether the user published it, as against one shared with them.
 */
owned: boolean, 
/**
 * Whether anyone else can open it by link.
 */
shared: boolean, 
/**
 * The folder it sits in, if any.
 */
folder_id: string | null, };

export type ArtifactVersion = { version: number, 
/**
 * The session that published it; none when the user restored it.
 */
session_id: string | null, created_at: number, 
/**
 * The version it restored, when it is a restore.
 */
restored_from: number | null, 
/**
 * Where this version's page is served: `/a/<id>/v/<version>`.
 */
url: string, };

export type ArtifactKind = "doc" | "slides" | "sheet" | "design" | "dashboard" | "whiteboard" | "other";

export type ArtifactFolder = { id: string, name: string, created_at: number, updated_at: number, };

export type ShareRole = "viewer" | "commenter" | "editor";

export type ArtifactShare = { 
/**
 * The secret part of the link, `/shared/a/<token>` in the app.
 */
token: string, role: ShareRole, created_at: number, };

export type ShareArtifactRequest = { role: ShareRole, };

export type SharedArtifact = { title: string, kind: ArtifactKind, version: number, updated_at: number, role: ShareRole, };

export type ArtifactComment = { id: number, author: string, body: string, created_at: number, parent_id?: number, 
/**
 * Whether the thread is resolved; set on its first comment.
 */
resolved: boolean, 
/**
 * Left by the owner in the app, as against through a link.
 */
by_owner: boolean, 
/**
 * The session the comment was sent to, once it was sent to the agent.
 */
sent_session_id?: string, };

export type NewArtifactCommentRequest = { author: string, body: string, 
/**
 * The comment this one answers, for a reply.
 */
parent_id?: number, };

export type OwnerArtifactCommentRequest = { body: string, parent_id?: number, };

export type ResolveArtifactCommentRequest = { resolved: boolean, };

export type BranchSessionRequest = { seq: number, text?: string, };

export type SessionBranch = { session_id: string, 
/**
 * The project it is in; absent for a chat.
 */
project_id?: string, title: string, created_at: number, 
/**
 * The user's message it split at; absent for the first session.
 */
seq?: number, };

export type SharedArtifactSource = { html: string, version: number, };

export type EditSharedArtifactRequest = { html: string, base_version: number, };

export type ArtifactFolderRequest = { name: string, };

export type MoveArtifactRequest = { folder_id: string | null, };

export type CreateArtifactFromTemplateRequest = { kind: ArtifactKind, 
/**
 * The page's title until the agent names it.
 */
title: string, 
/**
 * The folder to put it in, if any.
 */
folder_id: string | null, 
/**
 * What it should hold, for the agent to start from.
 */
brief: string | null, };

export type ArtifactFromTemplate = { artifact: Artifact, session: Session, };

export type WorkItem = { id: string, 
/**
 * A short number for people, counted from 1 as items are created.
 */
number: bigint, title: string, description: string, state: WorkItemState, priority: WorkItemPriority, labels: Array<string>, start_date: string | null, due_date: string | null, 
/**
 * Points, hours or whatever unit the person uses.
 */
estimate: number | null, 
/**
 * What kind of item it is, such as `task` or `bug` (#485 adds more).
 */
item_type: string, 
/**
 * The repository it belongs to, by project id.
 */
project_id: string | null, 
/**
 * The repository workflow state it stands in, when it has a
 * repository.
 */
state_id: string | null, 
/**
 * The pull request it is linked to, as a link or a number.
 */
pull_request: string | null, 
/**
 * The agent working on it.
 */
agent: string | null, created_at: bigint, updated_at: bigint, 
/**
 * Its custom properties' values, by property id (#485). Numbers,
 * dates and checkboxes are text too: `2.5`, `2027-01-31`, `true`.
 */
properties: { [key in string]: string }, 
/**
 * The customers it is linked to, by id (#495).
 */
customer_ids: Array<string>, };

export type WorkItemState = "backlog" | "todo" | "in_progress" | "done" | "cancelled";

export type WorkSessionStatus = "running" | "needs_input" | "review" | "done" | "idle";

export type WorkItemSession = { work_item_id: string, session: Session, 
/**
 * The session it was started under, for a sub-session.
 */
parent_session_id: string | null, status: WorkSessionStatus, 
/**
 * When it was started from the item.
 */
linked_at: number, };

export type StartWorkSessionRequest = { 
/**
 * Starts a sub-session under this session of the same item.
 */
parent_session_id: string | null, 
/**
 * The first message; the item's number, title and description when
 * absent.
 */
message: string | null, };

export type ChecksState = "pending" | "passing" | "failing";

export type WorkItemPullRequest = { pull_request: SessionPullRequest, 
/**
 * `None` when the pull request has no checks.
 */
checks: ChecksState | null, };

export type WorkItemPriority = "urgent" | "high" | "medium" | "low" | "none";

export type WorkStateGroup = "backlog" | "unstarted" | "started" | "completed" | "cancelled";

export type WorkState = { id: string, 
/**
 * The repository, by project id.
 */
project_id: string, name: string, group: WorkStateGroup, 
/**
 * Its place in the workflow, counted from 0.
 */
position: bigint, created_at: bigint, };

export type CreateWorkStateRequest = { name: string, group: WorkStateGroup, };

export type UpdateWorkStateRequest = { name?: string, group?: WorkStateGroup, };

export type ReorderWorkStatesRequest = { ids: Array<string>, };

export type WorkItemFilters = { states: Array<WorkItemState>, priorities: Array<WorkItemPriority>, 
/**
 * An item shows when it has any of these labels.
 */
labels: Array<string>, item_types: Array<string>, 
/**
 * Repositories, by project id.
 */
project_ids: Array<string>, start_from: string | null, start_to: string | null, due_from: string | null, due_to: string | null, 
/**
 * Words to find in the title or description, or `#N` for item N.
 */
search: string | null, 
/**
 * `true` keeps items linked to a pull request, `false` those without.
 */
with_pull_request: boolean | null, 
/**
 * An item shows when one of these agents works on it.
 */
agents: Array<string>, 
/**
 * An item shows when it passes every one of these (#485).
 */
properties: Array<WorkPropertyFilter>, 
/**
 * An item shows when it is linked to one of these customers (#495).
 */
customer_ids: Array<string>, };

export type WorkGroupBy = "none" | "state" | "priority" | "label";

export type WorkOrderBy = "updated" | "created" | "priority" | "due_date" | "number";

export type WorkProperty = "state" | "priority" | "labels" | "item_type" | "start_date" | "due_date" | "estimate" | "pull_request" | "agent";

export type WorkLayout = "list" | "board";

export type WorkViewDisplay = { layout: WorkLayout, group_by: WorkGroupBy, order_by: WorkOrderBy, properties: Array<WorkProperty>, };

export type WorkItemQuery = { filters: WorkItemFilters, order_by: WorkOrderBy, };

export type WorkView = { id: string, name: string, filters: WorkItemFilters, display: WorkViewDisplay, created_at: bigint, updated_at: bigint, };

export type AutomationTrigger = "item_created" | "item_updated" | "state_changed";

export type AutomationField = "state" | "priority" | "item_type" | "label" | "project";

export type AutomationCondition = { field: AutomationField, value: string, };

export type AutomationAction = { "kind": "set_state", state: WorkItemState, } | { "kind": "set_priority", priority: WorkItemPriority, } | { "kind": "add_label", label: string, } | { "kind": "archive_sessions" };

export type WorkAutomation = { id: string, name: string, enabled: boolean, trigger: AutomationTrigger, conditions: Array<AutomationCondition>, actions: Array<AutomationAction>, created_at: bigint, };

export type SaveWorkAutomationRequest = { name: string, enabled: boolean, trigger: AutomationTrigger, conditions: Array<AutomationCondition>, actions: Array<AutomationAction>, };

export type WorkAutomationRun = { id: bigint, automation_id: string, automation_name: string, work_item_id: string, at: bigint, 
/**
 * Sessions the run archived.
 */
archived_sessions: number, 
/**
 * Why the run could not finish, if it failed.
 */
error: string | null, };

export type WorkTemplate = { id: string, name: string, 
/**
 * The new item's title; the person may give another.
 */
title: string, description: string, priority: WorkItemPriority, labels: Array<string>, item_type: string, created_at: bigint, };

export type SaveWorkTemplateRequest = { name: string, title: string, description: string, priority: WorkItemPriority, labels: Array<string>, item_type: string, };

export type UseWorkTemplateRequest = { title: string | null, project_id: string | null, };

export type Customer = { id: string, name: string, email: string, company: string, notes: string, 
/**
 * How many work items are linked to them.
 */
item_count: number, created_at: bigint, updated_at: bigint, };

export type SaveCustomerRequest = { name: string, email: string, company: string, notes: string, };

export type LinkCustomerRequest = { customer_id: string, };

export type UsageProviderKind = "api_key" | "credits" | "subscription";

export type UsageMeter = { 
/**
 * What the meter measures, as a stable id the views name (such as
 * `key_limit`); a view shows an id it does not know as it is.
 */
label: string, 
/**
 * Percent used, from 0 to 100 (or more when over the limit).
 */
percent: number, 
/**
 * When the meter resets, in milliseconds since the Unix epoch.
 */
resets_at: number | null, };

export type UsageBalance = { 
/**
 * What the amount is, as a stable id the views name (such as
 * `spent` or `balance`).
 */
label: string, amount: number, 
/**
 * An ISO 4217 code such as `USD`, or `credits`.
 */
currency: string, };

export type UsageReport = { 
/**
 * The usage provider's id, such as `openrouter`.
 */
provider: string, 
/**
 * Which of the provider's accounts this is.
 */
account: string, meters: Array<UsageMeter>, balances: Array<UsageBalance>, 
/**
 * Requests the provider counted, when it reports them.
 */
requests: number | null, 
/**
 * Tokens the provider counted, when it reports them.
 */
tokens: number | null, 
/**
 * Running totals for each model, when the provider reports them
 * (#557).
 */
models: Array<UsageModel>, 
/**
 * When the reading was taken, in milliseconds since the Unix epoch.
 */
fetched_at: number, };

export type UsageAccount = { 
/**
 * The usage provider's id, such as `openrouter`.
 */
provider: string, 
/**
 * The provider's name, shown to the user.
 */
provider_name: string, kind: UsageProviderKind, 
/**
 * Which of the provider's accounts this is.
 */
account: string, 
/**
 * True when the provider has a key, so the host asks it.
 */
configured: boolean, 
/**
 * The newest reading, if one was taken.
 */
report: UsageReport | null, 
/**
 * Why the last request failed, if it did.
 */
last_error: string | null, 
/**
 * When the host asks again, in milliseconds since the Unix epoch.
 */
next_poll_at: number | null, };

export type UsageModel = { 
/**
 * The model's name as the provider gives it.
 */
model: string, requests: number | null, tokens: number | null, 
/**
 * Money spent on the model, in [`UsageModel::currency`].
 */
spent: number | null, 
/**
 * An ISO 4217 code such as `USD`, or `credits`.
 */
currency: string | null, };

export type UsagePeriodKind = "today" | "yesterday" | "week" | "month";

export type UsageBalanceChange = { 
/**
 * The balance's stable id, as in [`UsageBalance::label`].
 */
label: string, currency: string, start: number, end: number, };

export type UsagePeriod = { kind: UsagePeriodKind, 
/**
 * Where the period starts, in milliseconds since the Unix epoch.
 */
from: number, 
/**
 * Where the period ends, in milliseconds since the Unix epoch.
 */
to: number, 
/**
 * How many readings were taken in the period.
 */
readings: number, 
/**
 * False when the stored readings start after the period does, so the
 * figures cover only part of it.
 */
complete: boolean, 
/**
 * How many more requests the provider counted.
 */
requests: number | null, 
/**
 * How many more tokens the provider counted.
 */
tokens: number | null, balances: Array<UsageBalanceChange>, 
/**
 * What each model added over the period, largest spend first.
 */
models: Array<UsageModel>, };

export type UsageDay = { 
/**
 * The day in the host's time zone, as `YYYY-MM-DD`.
 */
date: string, 
/**
 * Where the day starts, in milliseconds since the Unix epoch.
 */
from: number, 
/**
 * How many readings were taken that day.
 */
readings: number, 
/**
 * Each meter's highest reading that day.
 */
meters: Array<UsageMeter>, 
/**
 * Each balance as the day's last reading had it.
 */
balances: Array<UsageBalance>, requests: number | null, tokens: number | null, };

export type UsageHistory = { provider: string, 
/**
 * The provider's name, shown to the user.
 */
provider_name: string, account: string, periods: Array<UsagePeriod>, days: Array<UsageDay>, };

export type UsagePace = { 
/**
 * The meter's stable id, as in [`UsageMeter::label`].
 */
label: string, 
/**
 * Percent used in the newest reading.
 */
percent: number, 
/**
 * When the provider says the meter resets.
 */
resets_at: number | null, 
/**
 * Percentage points used per hour over the last few hours of
 * readings, when there are enough of them.
 */
per_hour: number | null, 
/**
 * When the meter reaches 100 percent if it keeps filling at
 * `per_hour`. This is the one projection the Usage page shows; it is
 * worked out from provider-reported readings.
 */
runs_out_at: number | null, 
/**
 * True when, at this pace, the meter fills before it resets.
 */
burning: boolean, 
/**
 * True when the reset time has passed and no reading has shown the
 * reset yet.
 */
reset_due: boolean, 
/**
 * When a reading last showed the meter reset, within the last day.
 */
reset_seen_at: number | null, };

export type UsageBoardRow = { provider: string, 
/**
 * The provider's name, shown to the user.
 */
provider_name: string, account: string, meters: Array<UsagePace>, };

export type BudgetAction = "pause" | "free_models_only";

export type BudgetCaps = { daily: number | null, weekly: number | null, monthly: number | null, 
/**
 * The percent of a cap at which a warning appears.
 */
warn_percent: number, at_cap: BudgetAction, };

export type BudgetPeriod = "day" | "week" | "month";

export type BudgetLevel = "under" | "near" | "reached";

export type BudgetLine = { period: BudgetPeriod, 
/**
 * US dollars.
 */
cap: number, 
/**
 * US dollars spent since `from`.
 */
spent: number, 
/**
 * Milliseconds since the Unix epoch: when the period started.
 */
from: number, 
/**
 * Milliseconds since the Unix epoch: when it resets.
 */
until: number, level: BudgetLevel, };

export type BudgetStatus = { caps: BudgetCaps, lines: Array<BudgetLine>, 
/**
 * The cap that holds agents now, if any.
 */
reached: BudgetPeriod | null, };

export type MemoryAmount = { total: number, 
/**
 * Bytes free for a new process, page cache that can be dropped
 * included.
 */
available: number, };

export type GpuMemory = { name: string, memory: MemoryAmount, 
/**
 * True when the GPU shares system memory, as on Apple silicon, so its
 * memory is the RAM shown beside it, not more.
 */
shared: boolean, };

export type LocalModelFit = { model: string, 
/**
 * The model file's size in bytes.
 */
size: number, 
/**
 * About how many bytes a run needs: the file plus room for its context.
 */
needs: number, 
/**
 * True while the runtime holds it in memory already.
 */
loaded: boolean, fits: boolean, };

export type LocalRuntime = { provider: string, name: string, 
/**
 * False when it did not answer; its models are then unknown.
 */
reachable: boolean, models: Array<LocalModelFit>, };

export type LocalMemory = { 
/**
 * `None` where the host cannot read it.
 */
ram: MemoryAmount | null, 
/**
 * Empty without a GPU the host can read.
 */
gpus: Array<GpuMemory>, runtimes: Array<LocalRuntime>, 
/**
 * Milliseconds since the Unix epoch.
 */
read_at: number, };

export type ReviewProvider = "github" | "gitlab";

export type ReviewStyle = "strict" | "balanced" | "lenient" | "roast";

export type ReviewGate = "off" | "critical" | "high" | "medium" | "low";

export type ReviewScope = "all" | "selected";

export type ReviewDefaults = { 
/**
 * The model and thinking effort; the session default when `None`.
 */
model: SessionModel | null, gate: ReviewGate, style: ReviewStyle, 
/**
 * Follow the repository's REVIEW.md when it has one.
 */
use_review_md: boolean, 
/**
 * `owner/name` repositories whose guidelines reviews may read.
 */
guideline_repos: Array<string>, skip_bot_prs: boolean, 
/**
 * Resolve a review thread once a later push fixes it.
 */
resolve_fixed_threads: boolean, 
/**
 * What reviews look at most, such as `security` or `tests`.
 */
focus_areas: Array<string>, 
/**
 * Branch names or `*` patterns whose pull requests are not reviewed.
 */
skipped_branches: Array<string>, };

export type ReviewerConfig = { provider: ReviewProvider, 
/**
 * The master toggle: no pull request is reviewed while off.
 */
enabled: boolean, scope: ReviewScope, 
/**
 * `owner/name` of each repository reviewed when the scope is
 * `Selected`.
 */
repos: Array<string>, defaults: ReviewDefaults, 
/**
 * Per-repository changes to the defaults (#537).
 */
overrides: Array<ReviewOverride>, };

export type ReviewOverride = { 
/**
 * `owner/name`.
 */
repo: string, model: SessionModel | null, gate: ReviewGate | null, style: ReviewStyle | null, use_review_md: boolean | null, guideline_repos: Array<string> | null, skip_bot_prs: boolean | null, resolve_fixed_threads: boolean | null, focus_areas: Array<string> | null, skipped_branches: Array<string> | null, };

export type ReviewRepo = { 
/**
 * `owner/name`.
 */
full_name: string, private: boolean, };

export type ReviewRepos = { 
/**
 * False when the configured provider, GitHub or GitLab, is not
 * connected; then `repos` is empty.
 */
connected: boolean, repos: Array<ReviewRepo>, 
/**
 * Why the list could not be read, when it could not.
 */
error: string | null, };

export type ReviewJobState = "queued" | "running" | "done" | "failed";

export type ReviewTrigger = "opened" | "pushed" | "retry" | "rerun";

export type ReviewVerdict = "commented" | "changes_requested";

export type ReviewJob = { id: string, 
/**
 * `owner/name`.
 */
repo: string, number: bigint, title: string, author: string, url: string, head_sha: string, trigger: ReviewTrigger, state: ReviewJobState, verdict: ReviewVerdict | null, findings: bigint, summary: string | null, review_url: string | null, error: string | null, provider: string | null, model: string | null, 
/**
 * Milliseconds since the Unix epoch.
 */
created_at: bigint, started_at: bigint | null, finished_at: bigint | null, 
/**
 * Where the pull or merge request lives (#544).
 */
forge: ReviewProvider, };

export type ReviewSeverity = "critical" | "high" | "medium" | "low";

export type ReviewFinding = { severity: ReviewSeverity, path: string | null, 
/**
 * A line of the new file.
 */
line: number | null, title: string, body: string, 
/**
 * True when it was posted as an inline comment on that line.
 */
inline: boolean, 
/**
 * The diff lines around `line`, as the diff shows them.
 */
excerpt: Array<string>, };

export type ReviewJobDetail = { job: ReviewJob, findings: Array<ReviewFinding>, 
/**
 * From start to finish, in milliseconds.
 */
duration_ms: bigint | null, input_tokens: bigint | null, output_tokens: bigint | null, 
/**
 * In US dollars, when the model's prices are known.
 */
cost_usd: number | null, 
/**
 * What the job did, step by step, with secrets masked.
 */
log: string, 
/**
 * The job a retry or re-run repeats.
 */
retry_of: string | null, };

export type ReviewMemoryKind = "convention" | "architecture" | "feedback";

export type ReviewMemorySource = "human" | "thread" | "review_md";

export type ReviewMemory = { id: string, 
/**
 * `owner/name`, or none for every repository.
 */
repo: string | null, kind: ReviewMemoryKind, source: ReviewMemorySource, content: string, 
/**
 * Where an imported entry came from, such as a thread's address.
 */
source_ref: string | null, created_at: bigint, updated_at: bigint, };

export type ReviewMemoryInput = { 
/**
 * `owner/name`, or none for every repository.
 */
repo: string | null, kind: ReviewMemoryKind, content: string, };

export type ReviewMemoryClear = { 
/**
 * `global` for the entries for every repository, or `owner/name`.
 */
scope: string | null, kind: ReviewMemoryKind | null, source: ReviewMemorySource | null, 
/**
 * Text the entries hold.
 */
query: string | null, };

export type ReviewMemoryCleared = { removed: bigint, };

export type ReviewMemorySettings = { 
/**
 * Reviews read the memory for their repository.
 */
use_in_reviews: boolean, 
/**
 * Entries unchanged for this many days are deleted; 0 keeps them.
 */
retention_days: number, 
/**
 * At most this many entries are kept, the most recently changed;
 * 0 keeps them all.
 */
max_entries: number, 
/**
 * Resolved review threads with a reply become feedback entries (#542).
 */
capture_threads: boolean, 
/**
 * Each reviewed repository's REVIEW.md becomes convention entries
 * (#542).
 */
import_review_md: boolean, };

export type ReviewImportState = "imported" | "unchanged" | "missing" | "failed";

export type ReviewImport = { 
/**
 * `owner/name`.
 */
repo: string, state: ReviewImportState, 
/**
 * Entries the file became.
 */
entries: number, 
/**
 * When it was last checked, in milliseconds.
 */
checked_at: bigint, 
/**
 * When its entries last changed.
 */
changed_at: bigint | null, error: string | null, };

export type ReviewMemorySync = { imports: Array<ReviewImport>, 
/**
 * When resolved threads were last read, in milliseconds.
 */
threads_checked_at: bigint | null, 
/**
 * Pull requests whose threads were read then.
 */
threads_pulls: number, 
/**
 * Feedback entries added then.
 */
threads_captured: number, threads_error: string | null, 
/**
 * Why nothing could be read, such as GitHub not being connected.
 */
error: string | null, };

export type ReviewMetricsWeek = { 
/**
 * When the week starts, in milliseconds.
 */
start: bigint, 
/**
 * Pull requests whose first review finished this week.
 */
first_reviews: number, 
/**
 * The median time from opening to the first review, in milliseconds,
 * over those with a known opening time.
 */
first_review_ms: bigint | null, 
/**
 * Reviewed pull requests merged this week.
 */
merged: number, 
/**
 * The median time from opening to merging, in milliseconds.
 */
merge_ms: bigint | null, 
/**
 * Findings posted in reviews finished this week.
 */
findings_raised: number, 
/**
 * Findings gone from a review of a newer commit finished this week.
 */
findings_fixed: number, };

export type ReviewMetrics = { weeks: Array<ReviewMetricsWeek>, 
/**
 * Medians and totals over every week shown.
 */
first_review_ms: bigint | null, merge_ms: bigint | null, first_reviews: number, merged: number, findings_raised: number, findings_fixed: number, };

export type SeverityCounts = { critical: number, high: number, medium: number, low: number, info: number, };

export type SecurityOverview = { 
/**
 * Open findings.
 */
findings: SeverityCounts, 
/**
 * Open threats.
 */
threats: SeverityCounts, 
/**
 * Scans run so far.
 */
scans: number, 
/**
 * Scans queued or running.
 */
running: number, 
/**
 * When the latest scan started, in milliseconds.
 */
last_scan_at: number | null, };

export type StartSecurityScan = { 
/**
 * The repository (project) to scan.
 */
project_id: string, 
/**
 * The branch to scan; the working copy as it stands when empty.
 */
branch: string | null, 
/**
 * The scan type, e.g. `dependencies`.
 */
kind: string, };

export type SecurityScan = { id: string, 
/**
 * The repository's folder.
 */
repo: string, branch: string | null, kind: string, 
/**
 * `queued`, `running`, `done` or `failed`.
 */
state: string, 
/**
 * The session the scan made in its repository.
 */
session_id: string | null, 
/**
 * Findings it reported.
 */
findings: number, 
/**
 * Why it failed, or what it skipped.
 */
error: string | null, created_at: number, started_at: number | null, finished_at: number | null, };

export type SecurityFinding = { id: string, 
/**
 * `finding` or `threat`.
 */
kind: string, scan_id: string | null, repo: string, scanner: string, 
/**
 * `critical`, `high`, `medium`, `low` or `info`.
 */
severity: string, title: string, detail: string, package: string | null, version: string | null, advisory: string | null, 
/**
 * What to upgrade to, when a fix is known.
 */
fix: string | null, path: string | null, line: number | null, 
/**
 * `open`, `dismissed`, `false_positive` or `fixed`.
 */
status: string, 
/**
 * Why it was dismissed or marked a false positive.
 */
status_reason: string | null, 
/**
 * When its status last changed.
 */
status_at: number | null, 
/**
 * The work item that tracks its fix.
 */
work_item_id: string | null, created_at: number, updated_at: number, };

export type SetFindingStatus = { 
/**
 * `open`, `dismissed` or `false_positive`.
 */
status: string, reason: string | null, };

export type LinkFindingWorkItem = { work_item_id: string | null, };

export type SecuritySession = { session_id: string, 
/**
 * The project the session works in, to open it.
 */
project_id: string | null, title: string, 
/**
 * `scan` or `remediation`.
 */
kind: string, 
/**
 * True while its agent is working.
 */
running: boolean, scan_id: string | null, finding_id: string | null, finding_title: string | null, 
/**
 * The pull request a remediation opened. Its state is the last one
 * read from GitHub.
 */
pull_request: SessionPullRequest | null, created_at: number, };

export type SecurityConnection = { id: string, 
/**
 * The provider's id, e.g. `osv`.
 */
provider: string, name: string, 
/**
 * The repository it checks.
 */
project_id: string, 
/**
 * Its API, when not the provider's own.
 */
url: string | null, 
/**
 * `new`, `syncing`, `ok` or `error`.
 */
status: string, last_sync_at: number | null, last_error: string | null, 
/**
 * Findings the last good sync reported.
 */
findings: number, 
/**
 * Requests the provider allows, and how many are left, when it says.
 */
rate_limit: number | null, rate_remaining: number | null, 
/**
 * The end of its API key, when it has one.
 */
key_hint: string | null, created_at: number, };

export type CreateSecurityConnection = { provider: string, project_id: string, 
/**
 * The provider's name when left out.
 */
name: string | null, url: string | null, 
/**
 * For a provider that signs requests; kept in the secret store.
 */
api_key: string | null, };

export type SecurityProvider = { id: string, name: string, 
/**
 * `none` or `api_key`.
 */
auth: string, default_url: string, };

export type SecuritySimulation = { id: string, project_id: string, repo: string, 
/**
 * Scenario ids.
 */
scenarios: Array<string>, 
/**
 * `pending`, `rejected`, `running`, `done` or `failed`.
 */
state: string, session_id: string | null, 
/**
 * Threats it logged.
 */
threats: number, error: string | null, requested_at: number, decided_at: number | null, finished_at: number | null, };

export type RequestSecuritySimulation = { project_id: string, scenarios: Array<string>, };

export type SecurityScenario = { id: string, title: string, brief: string, };

export type AskSecurityBot = { repo: string | null, finding_id: string | null, };

export type SecurityBotEntry = { repo: string, bot_id: string, };

export type SecurityBotAccess = { plan: string, unlocked: boolean, plans: Array<string>, bots: Array<SecurityBotEntry>, };

export type SetSecurityPlan = { plan: string, };

export type Bot = { id: string, name: string, 
/**
 * How the bot behaves and speaks; its system instruction.
 */
persona: string, 
/**
 * `None` uses the saved default model.
 */
model: SessionModel | null, 
/**
 * The folder the bot works in.
 */
folder: string, approval_mode: ApprovalMode, 
/**
 * The engine that runs the bot, such as `ingenious`.
 */
engine: string, 
/**
 * The ids of the apps the bot may use.
 */
connected_apps: Array<string>, 
/**
 * What the bot is doing, as a DotMatrix state: `idle`, `thinking`,
 * `waiting` or `offline`.
 */
state: string, 
/**
 * The bot's chat session, once it has one.
 */
session_id: string | null, created_at: number, updated_at: number, 
/**
 * Where the bot's commands run (#532): `container`, a Docker
 * container that sleeps when idle, or `host`, this computer.
 */
computer: string, 
/**
 * The container's image; `None` uses the default one.
 */
computer_image: string | null, };

export type SaveBot = { name: string, persona: string, model: SessionModel | null, 
/**
 * Left out or empty, a new bot gets a folder of its own in the data
 * folder, and an edited one keeps its folder.
 */
folder: string | null, approval_mode: ApprovalMode, 
/**
 * Left out, `ingenious`.
 */
engine: string | null, connected_apps: Array<string>, 
/**
 * `container` or `host` (#532). Left out, a new bot gets a container
 * and an edited one keeps what it has. A bot on a CLI engine must use
 * `host`, since the tool runs on this computer.
 */
computer: string | null, 
/**
 * The container's image, such as `rust:1.85`; empty uses the default
 * one, and leaving it out of a change keeps it.
 */
computer_image: string | null, 
/**
 * Needed to move a bot onto this computer: the person has seen the
 * warning that it can then change anything their account can.
 */
host_ok: boolean, };

export type BotEngine = { id: string, name: string, 
/**
 * False when the engine cannot run on this machine.
 */
available: boolean, };

export type BotComputers = { 
/**
 * Whether Docker answers here; without it a bot in a container cannot
 * run commands, and never falls back to this computer.
 */
docker_available: boolean, 
/**
 * The image a container uses when the bot names none.
 */
default_image: string, 
/**
 * Minutes a container sleeps after, with no command run in it.
 */
idle_minutes: number, };

export type BotMemory = { 
/**
 * What the bot knows about the user; its sessions are told it.
 */
profile: string, 
/**
 * Entries the bot's sessions saved, newest first.
 */
entries: Array<MemoryEntry>, };

export type SaveBotProfile = { profile: string, };

export type BotSessionMatch = { session_id: string, title: string, 
/**
 * The app path that opens it.
 */
path: string, 
/**
 * The words around the best match.
 */
excerpt: Array<ExcerptPart>, updated_at: number, };

export type BotAuditEntry = { id: number, 
/**
 * The session it happened in; `None` for a message sent outside.
 */
session_id: string | null, 
/**
 * `bot`, or `user` for an answer to an approval.
 */
actor: string, 
/**
 * `tool_call`, `approval_requested`, `approval_approve`,
 * `approval_deny`, `approval_always_allow` or `message_sent`.
 */
action: string, 
/**
 * The tool, the command or file, or where a message went.
 */
target: string, 
/**
 * The call's arguments or the message, shortened.
 */
detail: string, 
/**
 * Unix milliseconds.
 */
at: number, };

export type Connector = { 
/**
 * The app's id, as a bot's connected apps list it.
 */
id: string, name: string, 
/**
 * Where to make the OAuth app whose client id and secret it needs.
 */
setup_url: string, 
/**
 * The address to give that OAuth app as its redirect (callback) URL.
 */
redirect_uri: string, 
/**
 * Whether it can also be connected with a personal access token.
 */
takes_key: boolean, 
/**
 * Whether the OAuth app's client id and secret are saved.
 */
client_saved: boolean, 
/**
 * Whether it is connected now.
 */
connected: boolean, 
/**
 * How it was connected: `oauth` or `key`.
 */
auth: string | null, 
/**
 * The account it acts as, when the app said.
 */
account: string | null, 
/**
 * Asks before each of its actions, in every approval mode.
 */
ask_every_time: boolean, connected_at: number | null, 
/**
 * What a bot can do with it, each a tool.
 */
actions: Array<ConnectorAction>, };

export type ConnectorAction = { name: string, description: string, };

export type SaveConnectorClient = { client_id: string, client_secret: string, };

export type ConnectorKey = { token: string, };

export type ConnectorAuthorize = { url: string, };

export type ConnectorSettings = { ask_every_time: boolean, };

export type SpeechSettings = { 
/**
 * `openai`, `custom`, or `None` when voice is not set up.
 */
provider: string | null, 
/**
 * The provider's name as the app shows it.
 */
name: string | null, 
/**
 * A custom provider's OpenAI-compatible address, such as
 * `http://127.0.0.1:8000/v1`.
 */
base_url: string, transcribe_model: string, speak_model: string, voice: string, 
/**
 * Whether the provider has a key to use: OpenAI's saved key, or a
 * custom provider's own.
 */
key_saved: boolean, };

export type SaveSpeechSettings = { provider: string | null, base_url: string, transcribe_model: string, speak_model: string, voice: string, 
/**
 * A custom provider's key; `None` keeps the saved one, empty removes
 * it.
 */
key: string | null, };

export type SpeechText = { text: string, };

export type BotVoiceReply = { heard: string, reply: string, 
/**
 * The speech provider's name.
 */
provider: string, 
/**
 * The reply spoken, as base64 MP3, when speaking was asked for.
 */
audio: string | null, 
/**
 * Why the reply could not be spoken, when it was asked for.
 */
speak_error: string | null, };

export type PluginCatalogue = { 
/**
 * The registry read, when one is set (`INGENIOUS_REGISTRY`).
 */
registry: string | null, 
/**
 * Why the registry could not be read.
 */
problem: string | null, plugins: Array<CataloguePlugin>, };

export type CataloguePlugin = { 
/**
 * Its package id.
 */
id: string, name: string, description: string, 
/**
 * Its newest version.
 */
version: string, 
/**
 * What it asks to be allowed to do.
 */
permissions: Array<string>, 
/**
 * The version installed, if any.
 */
installed: string | null, 
/**
 * Installed and not switched off.
 */
enabled: boolean, 
/**
 * Installed, switched on, with every permission granted, and its
 * integrity checked, so it loads.
 */
loaded: boolean, };

export type InstallPluginRequest = { 
/**
 * Accept a package no trusted key signed.
 */
allow_unsigned: boolean, };

export type CreateBotRoutine = { name: string, prompt: string, rule: ScheduleRule, };

export type Gateway = { id: string, 
/**
 * `telegram`, `discord`, `slack`, `email`, `whatsapp` or `signal`.
 */
platform: string, name: string, bot_id: string, 
/**
 * Reading and answering messages now.
 */
enabled: boolean, 
/**
 * The platform account the token belongs to, such as `@ada_bot`.
 */
account: string, 
/**
 * The last problem reaching the platform, if any.
 */
status: string | null, created_at: number, 
/**
 * Who may message the bot: `pairing` (unknown senders get a code to
 * approve) or `allowlist` (only paired senders).
 */
access: string, 
/**
 * Platform settings that are not secret, such as an email gateway's
 * servers and address (#529), or the verify token a WhatsApp gateway
 * made for Meta's webhook check (#530).
 */
settings: { [key in string]: string }, };

export type SaveGateway = { 
/**
 * `telegram`, `discord`, `slack`, `email`, `whatsapp` or `signal`;
 * only read when creating. Signal needs no token.
 */
platform: string | null, name: string, bot_id: string, token: string | null, enabled: boolean, 
/**
 * `pairing` or `allowlist`; a new gateway starts with `pairing`, and
 * leaving it out of a change keeps what it was.
 */
access: string | null, 
/**
 * Slack's app-level token, for its live events, or the WhatsApp app's
 * secret, which signs its webhook deliveries; kept unchanged when left
 * out of a change.
 */
app_token: string | null, 
/**
 * Platform settings that are not secret; left out of a change, they
 * stay as they were. An email gateway needs `address`, `imap_host`
 * and `smtp_host`, and may give `username`, `imap_port` and
 * `smtp_port`. WhatsApp needs `phone_number_id`; Signal needs `number`
 * and may give `service`, the signal-cli REST service's address.
 */
settings: { [key in string]: string } | null, };

export type GatewayChat = { chat: string, title: string, session_id: string, last_at: number, };

export type GatewaySender = { 
/**
 * The platform's id for them.
 */
sender: string, name: string, paired_at: number, };

export type GatewayPairing = { sender: string, name: string, code: string, created_at: number, };

export type ResponderRule = { keyword: string, bot_id: string, };

export type BotChannel = { id: string, name: string, 
/**
 * What every bot in the channel is told.
 */
instructions: string, 
/**
 * The folder the channel's bots work in.
 */
folder: string, 
/**
 * The bots in the channel, by id.
 */
roster: Array<string>, 
/**
 * Checked in order after an @mention; the first match answers.
 */
rules: Array<ResponderRule>, 
/**
 * The bot that answers when no mention or rule picks one; the first
 * bot of the roster when `None`.
 */
default_bot: string | null, 
/**
 * The bot answering now, if one is.
 */
answering: string | null, 
/**
 * Whether bots take turns by themselves until one is done (#522).
 */
auto: boolean, 
/**
 * The most bot turns one message leads to, handoffs included.
 */
turn_limit: number, created_at: number, updated_at: number, };

export type SaveBotChannel = { name: string, instructions: string, 
/**
 * Left out or empty, a new channel gets a folder of its own in the
 * data folder, and an edited one keeps its folder.
 */
folder: string | null, roster: Array<string>, rules: Array<ResponderRule>, default_bot: string | null, 
/**
 * Auto mode (#522).
 */
auto: boolean, 
/**
 * The most bot turns one message leads to, from 1 to 20; 6 when left
 * out.
 */
turn_limit: number | null, };

export type BotChannelMessage = { id: number, 
/**
 * `user`, `bot` or `notice`.
 */
author: string, bot_id: string | null, 
/**
 * The bot's name as it is now, for a bot's message.
 */
bot_name: string | null, text: string, 
/**
 * The session the bot answered in, to follow or approve its work.
 */
session_id: string | null, created_at: number, };

export type PostBotChannelMessage = { text: string, };

export type Toolset = { 
/**
 * `files`, `shell` and the other built-in ids, or `mcp:<server>`,
 * `plugin:<id>` and `rpc:<bridge>`.
 */
id: string, name: string, description: string, 
/**
 * `built_in`, `mcp`, `plugin` or `rpc`.
 */
kind: string, 
/**
 * False for `core`, which is always on.
 */
optional: boolean, 
/**
 * The names of its tools.
 */
tools: Array<string>, };

export type ToolsetChoice = { toolsets: Array<string> | null, };

export type CreateWorkViewRequest = { name: string, filters: WorkItemFilters, display: WorkViewDisplay, };

export type UpdateWorkViewRequest = { name?: string, filters?: WorkItemFilters, display?: WorkViewDisplay, };

export type CreateWorkItemRequest = { title: string, description?: string, state?: WorkItemState, priority?: WorkItemPriority, labels?: Array<string>, start_date?: string, due_date?: string, estimate?: number, item_type?: string, project_id?: string, 
/**
 * A state of the repository's workflow; without one, the item takes
 * the first state in the group of `state`.
 */
state_id?: string, pull_request?: string, agent?: string, };

export type UpdateWorkItemRequest = { title?: string, description?: string, state?: WorkItemState, priority?: WorkItemPriority, labels?: Array<string>, start_date?: string | null, due_date?: string | null, estimate?: number | null, item_type?: string, project_id?: string | null, 
/**
 * Moves the item to this state of its repository's workflow.
 */
state_id?: string, 
/**
 * A `null` or empty text unlinks the pull request.
 */
pull_request?: string | null, 
/**
 * A `null` or empty text clears the agent.
 */
agent?: string | null, 
/**
 * Sets custom properties by id; a `null` or empty value clears one.
 */
properties?: Record<string, string | null>, };

export type WorkItemActivity = { id: bigint, work_item_id: string, 
/**
 * `created`, or the field that changed, such as `state`.
 */
field: string, from: string | null, to: string | null, at: bigint, };

export type WorkPropertyKind = "text" | "number" | "date" | "select" | "checkbox";

export type WorkItemProperty = { id: string, 
/**
 * The key of the type it belongs to.
 */
item_type: string, name: string, kind: WorkPropertyKind, 
/**
 * The choices of a `select` property; empty for other kinds.
 */
options: Array<string>, position: bigint, };

export type WorkItemType = { 
/**
 * What items store as their `item_type`, such as `bug`.
 */
key: string, name: string, 
/**
 * Task and Bug come with Ingenious and can't be removed.
 */
built_in: boolean, properties: Array<WorkItemProperty>, };

export type CreateWorkItemTypeRequest = { name: string, };

export type CreateWorkPropertyRequest = { name: string, kind: WorkPropertyKind, 
/**
 * The choices of a `select` property.
 */
options: Array<string>, };

export type WorkPropertyFilter = { property_id: string, value: string, };

export type WorkRelationKind = "blocks" | "blocked_by" | "relates_to" | "duplicates" | "duplicated_by";

export type WorkItemLink = { id: string, number: bigint, title: string, state: WorkItemState, item_type: string, };

export type WorkItemRelation = { kind: WorkRelationKind, item: WorkItemLink, };

export type WorkItemRelations = { parent: WorkItemLink | null, children: Array<WorkItemLink>, children_done: number, relations: Array<WorkItemRelation>, };

export type SetWorkItemParentRequest = { number: number | null, };

export type AddWorkRelationRequest = { kind: WorkRelationKind, number: bigint, };

export type WorkCycle = { id: string, name: string, 
/**
 * The first day, as YYYY-MM-DD.
 */
start_date: string, 
/**
 * The last day, as YYYY-MM-DD.
 */
end_date: string, items: Array<WorkItemLink>, 
/**
 * How many of `items` are done or cancelled.
 */
done: number, };

export type WorkModule = { id: string, name: string, description: string, items: Array<WorkItemLink>, 
/**
 * How many of `items` are done or cancelled.
 */
done: number, };

export type CreateWorkCycleRequest = { name: string, start_date: string, end_date: string, };

export type CreateWorkModuleRequest = { name: string, description: string, };

export type AddWorkGroupItemRequest = { number: bigint, };

export type InitiativeEpic = { item: WorkItemLink, 
/**
 * How many of its sub-items are done or cancelled; an epic with no
 * sub-items counts as one, itself.
 */
done: number, total: number, };

export type WorkInitiative = { id: string, name: string, description: string, 
/**
 * The day it aims for, as YYYY-MM-DD.
 */
target_date: string | null, epics: Array<InitiativeEpic>, 
/**
 * Progress over all its epics' sub-items.
 */
done: number, total: number, };

export type WorkRelease = { id: string, 
/**
 * The version, such as `2.1`.
 */
name: string, description: string, 
/**
 * The day it ships, as YYYY-MM-DD.
 */
target_date: string | null, items: Array<WorkItemLink>, 
/**
 * How many of `items` are done or cancelled.
 */
done: number, 
/**
 * Release notes in Markdown, made from its done items.
 */
notes: string, };

export type CreateWorkPlanRequest = { name: string, description: string, target_date: string | null, };

export type WorkWidgetKind = "count" | "by_state" | "by_priority" | "burnup" | "trend";

export type WorkWidget = { 
/**
 * Left empty on a new widget; the server gives it one.
 */
id: string, kind: WorkWidgetKind, 
/**
 * The cycle a burn-up charts.
 */
cycle_id: string | null, };

export type WorkDashboard = { id: string, name: string, widgets: Array<WorkWidget>, };

export type SaveWorkDashboardRequest = { name: string, widgets: Array<WorkWidget>, };

export type WorkBucket = { 
/**
 * The state or priority, as the API writes it.
 */
key: string, count: number, };

export type WorkTrendPoint = { 
/**
 * The day, as YYYY-MM-DD in UTC.
 */
day: string, created: number, 
/**
 * Items moved to done or cancelled that day.
 */
completed: number, };

export type InspectTargets = { 
/**
 * `.env` files, as `/`-separated paths in the folder.
 */
env_files: Array<string>, 
/**
 * SQLite databases (`.db`, `.sqlite`, `.sqlite3`), likewise.
 */
sqlite_files: Array<string>, };

export type EnvEntry = { key: string, 
/**
 * How many characters the value has.
 */
length: number, };

export type EnvFile = { path: string, entries: Array<EnvEntry>, };

export type EnvValue = { key: string, value: string, };

export type DbTable = { 
/**
 * The name to ask for its rows by; `schema.table` for Postgres.
 */
name: string, 
/**
 * True for a view.
 */
view: boolean, };

export type DbRows = { table: string, columns: Array<string>, 
/**
 * `null` for a SQL NULL.
 */
rows: Array<Array<string | null>>, 
/**
 * The first row's place in the table, from 0.
 */
offset: number, 
/**
 * True when the table has rows after this page.
 */
more: boolean, };

export type PostgresRequest = { url: string, 
/**
 * The table to read rows of; none to list the tables.
 */
table?: string, offset: number, };

export type ContainerInfo = { id: string, name: string, image: string, 
/**
 * Docker's own words, like "Up 2 hours".
 */
status: string, ports: string, };

export type ContainerStatus = { 
/**
 * False when Docker isn't installed or isn't running.
 */
available: boolean, containers: Array<ContainerInfo>, 
/**
 * What Docker said when it couldn't list them.
 */
problem?: string, };

export type WorkAnalytics = { total: number, 
/**
 * Items not done or cancelled.
 */
open: number, by_state: Array<WorkBucket>, by_priority: Array<WorkBucket>, 
/**
 * One point a day, oldest first, ending today.
 */
trend: Array<WorkTrendPoint>, };

export type WorkBurnupPoint = { 
/**
 * The day, as YYYY-MM-DD in UTC.
 */
day: string, 
/**
 * Items in the cycle that existed by the end of the day.
 */
scope: number, 
/**
 * Of those, the ones done or cancelled by the end of the day.
 */
done: number, };

export type WorkBurnup = { cycle_id: string, name: string, points: Array<WorkBurnupPoint>, };

export type WikiPage = { id: string, 
/**
 * The page it sits under, or `null` at the top.
 */
parent_id: string | null, title: string, 
/**
 * Markdown.
 */
body: string, 
/**
 * The work items named as `#number` in the body, in number order.
 */
mentions: Array<WorkItemLink>, created_at: bigint, updated_at: bigint, };

export type CreateWikiPageRequest = { title: string, parent_id?: string, body: string, };

export type UpdateWikiPageRequest = { title?: string, body?: string, parent_id?: string | null, };

export type BinnedWorkItem = { item: WorkItem, 
/**
 * When it was archived or moved to Trash.
 */
at: bigint, };

export type PinCheckpointRequest = { pinned: boolean, };

export type CodeSymbol = { name: string, 
/**
 * `function`, `struct`, `enum`, `trait`, `type`, `module`, `const`,
 * `macro`, `class` or `interface`.
 */
kind: string, path: string, line: number, 
/**
 * `rust`, `typescript` or `python`.
 */
language: string, };

export type CodeDependent = { path: string, line: number, 
/**
 * The import as written.
 */
target: string, };

export type CodeIndexStatus = { files: number, symbols: number, imports: number, 
/**
 * Files read again by this refresh.
 */
changed: number, 
/**
 * Files dropped by this refresh.
 */
removed: number, };

export type CheckpointRetention = { days: number, count: number, };

export type WorkLog = { id: string, work_item_id: string, 
/**
 * When the work started, in milliseconds since the epoch.
 */
started_at: bigint, 
/**
 * Whole minutes; 0 while the timer still runs.
 */
minutes: bigint, note: string, 
/**
 * True while this entry's timer runs.
 */
running: boolean, status: WorkLogStatus, 
/**
 * When it was last approved or sent back.
 */
reviewed_at: number | null, created_at: bigint, updated_at: bigint, };

export type WorkLogs = { 
/**
 * Newest first.
 */
entries: Array<WorkLog>, 
/**
 * Every finished entry's minutes added up.
 */
total_minutes: bigint, };

export type AddWorkLogRequest = { 
/**
 * Also read as `duration`, as Plane's worklog API names it.
 */
minutes: bigint, 
/**
 * Also read as `description`, as Plane's worklog API names it.
 */
note: string, 
/**
 * When the work started; now when left out.
 */
started_at?: bigint, };

export type UpdateWorkLogRequest = { minutes?: bigint, note?: string, };

export type WorkLogStatus = "draft" | "submitted" | "approved";

export type TimesheetRow = { item: WorkItemLink, 
/**
 * Minutes logged on each of the timesheet's days, in order.
 */
minutes: Array<bigint>, total_minutes: bigint, 
/**
 * Its finished entries in the range, oldest first.
 */
entries: Array<WorkLog>, };

export type Timesheet = { 
/**
 * Each day of the range, as YYYY-MM-DD.
 */
days: Array<string>, rows: Array<TimesheetRow>, 
/**
 * Minutes on each day over all items.
 */
day_totals: Array<bigint>, total_minutes: bigint, 
/**
 * How many entries stand at each step of the approval flow.
 */
draft: number, submitted: number, approved: number, };

export type TimesheetRangeRequest = { 
/**
 * The first day, as YYYY-MM-DD.
 */
from: string, 
/**
 * The last day, as YYYY-MM-DD.
 */
to: string, 
/**
 * The device's minutes ahead of UTC.
 */
offset: number, };

export type ModelOption = { id: string, name: string, 
/**
 * The efforts this model accepts; empty when it has no effort setting.
 */
efforts: Array<ReasoningEffort>, 
/**
 * What the model offers and charges, as far as Ingenious knows.
 */
details: ModelDetails, };

export type FigureSourceKind = "catalog" | "provider" | "user";

export type FigureSource = { kind: FigureSourceKind, name: string, 
/**
 * `YYYY-MM-DD`; `None` for a figure saved before sources had dates.
 */
date: string | null, };

export type Figure = { value: number, source: FigureSource, };

export type Capability = { value: boolean, source: FigureSource, };

export type ModelDetails = { 
/**
 * How many tokens the model's context holds.
 */
context_window: Figure | null, 
/**
 * The longest reply, in tokens.
 */
max_output: Figure | null, input_price: Figure | null, output_price: Figure | null, cache_read_price: Figure | null, cache_write_price: Figure | null, tools: Capability | null, images: Capability | null, reasoning: Capability | null, };

export type ProviderOption = { id: string, name: string, models: Array<ModelOption>, };

export type ModelCatalog = { providers: Array<ProviderOption>, 
/**
 * The choice used when a session is created without one; `None` when
 * no provider is configured.
 */
default: SessionModel | null, };

export type CreateSessionRequest = { 
/**
 * The model to use; the saved default when left out.
 */
model: SessionModel | null, 
/**
 * The approval mode; the saved default when left out.
 */
approval_mode: ApprovalMode | null, 
/**
 * For a chat, the chat folder to start it in, whose instruction it
 * keeps from now on (PRD §6.2 Chats).
 */
folder_id?: string, 
/**
 * For a project's session, true starts it in a new git worktree on a
 * branch of its own, so its edits never touch the project's working
 * copy (PRD §6.3 Isolated workspaces).
 */
worktree?: boolean, };

export type SessionDefaults = { 
/**
 * `None` uses the first provider's first model.
 */
model: SessionModel | null, approval_mode: ApprovalMode, 
/**
 * Whether new sessions start in Plan or Build mode.
 */
work_mode: WorkMode, 
/**
 * The toolsets new sessions and chats start with; `None` turns every
 * toolset on (#572). A bot's chat keeps the bot's.
 */
toolsets: Array<string> | null, 
/**
 * The Docker image a repository opened for the first time runs its
 * commands in; `None` keeps the local sandbox (#572).
 */
docker_image: string | null, };

export type ServerInfo = { 
/**
 * The server's version.
 */
version: string, 
/**
 * The folder holding its database, keys and session logs.
 */
data_dir: string, };

export type UpdateCheck = { 
/**
 * This build's version.
 */
current: string, 
/**
 * The latest release's version, when there is one.
 */
latest: string | null, 
/**
 * Whether the latest release is later than this build.
 */
newer: boolean, 
/**
 * The release's page, where it is downloaded.
 */
url: string | null, 
/**
 * False when the check is turned off on this host.
 */
checking: boolean, };

export type PrerequisiteKind = "git" | "sandbox";

export type Prerequisite = { kind: PrerequisiteKind, ok: boolean, 
/**
 * What was found when it is met, such as git's version; otherwise
 * what is wrong and how to fix it.
 */
detail: string, };

export type FirstRunChecklist = { 
/**
 * A model provider can serve a session.
 */
provider: boolean, 
/**
 * A project is open.
 */
project: boolean, 
/**
 * A chat was started.
 */
chat: boolean, 
/**
 * A session was started in a project.
 */
session: boolean, };

export type PlaybookStep = { title: string, 
/**
 * What the agent is asked to do.
 */
prompt: string, 
/**
 * True when the step needs the user's approval before it runs.
 */
risky: boolean, };

export type Playbook = { 
/**
 * Lowercase letters, digits and hyphens; unique in a gallery.
 */
name: string, title: string, description: string, version: number, tags: Array<string>, 
/**
 * The text before the first step.
 */
overview: string, steps: Array<PlaybookStep>, };

export type PlaybookProblem = { line: number, message: string, };

export type ValidatePlaybook = { text: string, };

export type PlaybookCheck = { playbook: Playbook | null, problems: Array<PlaybookProblem>, };

export type PlaybookRunStep = { title: string, risky: boolean, status: string, };

export type PlaybookRun = { id: string, name: string, title: string, project_id: string, session_id: string | null, status: string, 
/**
 * The index of the current step; the step count once done.
 */
current_step: number, steps: Array<PlaybookRunStep>, error: string | null, 
/**
 * True when the run can be resumed.
 */
resumable: boolean, created_at: number, updated_at: number, };

export type StartPlaybookRun = { project_id: string, name: string | null, text: string | null, 
/**
 * The installed package whose playbook `name` is; `None` for a
 * bundled one (#612).
 */
package_id: string | null, };

export type GalleryPlaybook = { playbook: Playbook, 
/**
 * The package it came from; `None` for a bundled playbook.
 */
package_id: string | null, package_name: string | null, };

export type CreateSampleProject = { 
/**
 * An absolute path to an existing folder.
 */
parent: string, };

export type SessionKind = "project" | "chat";

export type Session = { id: string, 
/**
 * `None` for a chat.
 */
project_id: string | null, kind: SessionKind, 
/**
 * A chat's scratch folder; `None` for a project's session.
 */
folder: string | null, title: string, created_at: number, updated_at: number, 
/**
 * True while the agent is working in this session.
 */
running: boolean, 
/**
 * True while an approval card or a question waits for the user's
 * answer (PRD 2.0 §19.2); absent otherwise.
 */
awaiting_approval?: boolean, 
/**
 * The model the session was started with; `None` for sessions created
 * before models could be picked.
 */
model: SessionModel | null, approval_mode: ApprovalMode, 
/**
 * Plan or Build; Build for sessions from before the choice existed.
 */
work_mode: WorkMode, 
/**
 * Pinned sessions stay at the top of the project's list.
 */
pinned: boolean, 
/**
 * Archived sessions are hidden from the list until restored.
 */
archived: boolean, 
/**
 * The chat folder a chat is filed under; absent outside one.
 */
chat_folder_id?: string, 
/**
 * The project agent the session acts as, by name; absent for the
 * default agent.
 */
agent?: string, 
/**
 * The git worktree the session works in instead of its project's
 * folder; absent for every other session.
 */
worktree?: SessionWorktree, };

export type SessionWorktree = { 
/**
 * The worktree's folder.
 */
path: string, 
/**
 * The branch made for it when the session started.
 */
branch: string, 
/**
 * True once the worktree's folder is gone, as after it was removed.
 */
removed: boolean, };

export type ChatFolder = { id: string, name: string, instruction: string, created_at: number, 
/**
 * The names of its reference files, sorted; each new chat in it gets
 * read-only copies in its `reference/` folder.
 */
files: Array<string>, 
/**
 * The model a new chat in it starts with; none for the saved default.
 */
model: SessionModel | null, 
/**
 * A chat project, or a waypoint (PRD 2.0 §7).
 */
kind: ChatFolderKind, 
/**
 * A waypoint's context: notes every chat started from it reads after
 * the instruction. Empty for a project.
 */
context: string, };

export type ChatFolderKind = "project" | "waypoint";

export type CreateChatFolderRequest = { name: string, instruction: string, model?: SessionModel, 
/**
 * A project unless given.
 */
kind?: ChatFolderKind, 
/**
 * A waypoint's context; refused for a project.
 */
context?: string, };

export type UpdateChatFolderRequest = { name?: string, instruction?: string, 
/**
 * A new default model.
 */
model?: SessionModel, 
/**
 * Go back to the saved default model.
 */
clear_model?: boolean, 
/**
 * A waypoint's new context; refused for a project.
 */
context?: string, };

export type Scratchpad = { id: string, title: string, body: string, 
/**
 * The template it was started from; `blank` when none.
 */
template: string, 
/**
 * The chat beside it, once opened.
 */
chat_id?: string, created_at: number, 
/**
 * When it last changed, by the user or by its chat; a save names it
 * to find out whether the chat added text meanwhile.
 */
updated_at: number, 
/**
 * The Work Wiki page it was promoted to (#614).
 */
wiki_page_id?: string, 
/**
 * The artifact it was published as (#614).
 */
artifact_id?: string, };

export type ScratchpadVersionSource = "create" | "edit" | "chat" | "restore";

export type ScratchpadVersion = { seq: number, title: string, body: string, saved_at: number, source: ScratchpadVersionSource, };

export type CreateScratchpadRequest = { title?: string, body?: string, template?: string, };

export type UpdateScratchpadRequest = { title: string, body: string, 
/**
 * The `updated_at` the editor last read. When the scratchpad changed
 * since, the save is refused with `scratchpad_changed`.
 */
base?: number, };

export type FoundSession = { project_name: string | null, id: string, 
/**
 * `None` for a chat.
 */
project_id: string | null, kind: SessionKind, 
/**
 * A chat's scratch folder; `None` for a project's session.
 */
folder: string | null, title: string, created_at: number, updated_at: number, 
/**
 * True while the agent is working in this session.
 */
running: boolean, 
/**
 * True while an approval card or a question waits for the user's
 * answer (PRD 2.0 §19.2); absent otherwise.
 */
awaiting_approval?: boolean, 
/**
 * The model the session was started with; `None` for sessions created
 * before models could be picked.
 */
model: SessionModel | null, approval_mode: ApprovalMode, 
/**
 * Plan or Build; Build for sessions from before the choice existed.
 */
work_mode: WorkMode, 
/**
 * Pinned sessions stay at the top of the project's list.
 */
pinned: boolean, 
/**
 * Archived sessions are hidden from the list until restored.
 */
archived: boolean, 
/**
 * The chat folder a chat is filed under; absent outside one.
 */
chat_folder_id?: string, 
/**
 * The project agent the session acts as, by name; absent for the
 * default agent.
 */
agent?: string, 
/**
 * The git worktree the session works in instead of its project's
 * folder; absent for every other session.
 */
worktree?: SessionWorktree, };

export type OpenProjectRequest = { path: string, };

export type RenameProjectRequest = { name: string, };

export type UpdateSessionRequest = { title?: string, pinned?: boolean, archived?: boolean, 
/**
 * For a chat, the chat folder to file it under, or `null` for none
 * (PRD §6.2 Chats). Moving keeps the instruction and reference files
 * the chat started with.
 */
chat_folder_id?: string | null, };

export type MoveToProjectRequest = { 
/**
 * The existing folder the project's folder is made in.
 */
parent: string, 
/**
 * The project folder's name; no folder of that name may exist yet.
 */
name: string, };

export type PresentedFiles = { files: Array<PresentedFile>, };

export type PresentedFile = { 
/**
 * Relative to the session's folder, `/`-separated.
 */
path: string, 
/**
 * The file's name.
 */
name: string, };

export type ScheduleRule = { "kind": "after", seconds: number, } | { "kind": "at", at: string, } | { "kind": "every", seconds: number, } | { "kind": "daily", hour: number, minute: number, } | { "kind": "weekly", weekday: number, hour: number, minute: number, } | { "kind": "cron", expression: string, } | { "kind": "rrule", rrule: string, start: string, };

export type ScheduleTarget = { "kind": "session", session_id: string, } | { "kind": "new_once" } | { "kind": "new" };

export type ScheduleState = "active" | "paused" | "ended";

export type ScheduleTemplate = { id: string, name: string, 
/**
 * What the task does, in a sentence.
 */
description: string, prompt: string, rule: ScheduleRule, target: ScheduleTarget, };

export type CreateFromTemplateRequest = { model: SessionModel, folder_id?: string, };

export type Schedule = { id: string, name: string, prompt: string, rule: ScheduleRule, model: SessionModel, 
/**
 * The chat folder its runs' chats are filed in; `None` for none.
 */
folder_id: string | null, paused: boolean, state: ScheduleState, 
/**
 * When it ended; `None` unless its state is `ended`.
 */
ended_at: number | null, created_at: number, 
/**
 * When the rule was last set, which `after` and `every` count from.
 */
rule_set_at: number, 
/**
 * When it next runs; `None` while paused or once a rule that runs
 * once (`after`, `at`, or an `rrule` that ends) has no time left.
 */
next_run_at: number | null, target: ScheduleTarget, 
/**
 * The session a `new_once` target delivers into: reserved when the
 * target was set, and made on its first delivery. `None` for the
 * other targets.
 */
reserved_session_id: string | null, 
/**
 * The template it was made from, such as `daily_digest`; `None` for a
 * task made from scratch.
 */
template: string | null, };

export type CreateScheduleRequest = { name: string, prompt: string, rule: ScheduleRule, model: SessionModel, folder_id?: string, 
/**
 * Where it delivers; a new session for each delivery when left out.
 */
target?: ScheduleTarget, };

export type UpdateScheduleRequest = { name?: string, prompt?: string, rule?: ScheduleRule, model?: SessionModel, 
/**
 * The chat folder to file runs' chats in, or `null` for none.
 */
folder_id?: string | null, 
/**
 * Where it delivers. A new `new_once` target reserves a new session.
 */
target?: ScheduleTarget, };

export type ScheduleRunStatus = "running" | "completed" | "failed" | "interrupted" | "skipped";

export type ScheduleRun = { id: string, schedule_id: string, 
/**
 * The chat the run started; `None` when it could not start one.
 */
session_id: string | null, 
/**
 * When the run was due.
 */
due_at: number, started_at: number, 
/**
 * `None` while it runs.
 */
finished_at: number | null, status: ScheduleRunStatus, 
/**
 * True when it started late because Ingenious was not running at its
 * due time.
 */
late: boolean, 
/**
 * Why it failed or stopped.
 */
error: string | null, 
/**
 * The result files the run presented.
 */
files: Array<PresentedFile>, };

export type OpenApp = "file_manager" | "vs_code" | "terminal" | "default_app";

export type OpenInRequest = { app: OpenApp, 
/**
 * A file in the project to open instead of the project's folder.
 * `FileManager` then shows the file in its folder.
 */
path: string | null, 
/**
 * An application from the file's list to open it with, by its path.
 */
application: string | null, };

export type FileApplication = { 
/**
 * Where the program is installed; it names the program in requests.
 */
path: string, name: string, 
/**
 * True for the program the system opens this kind of file with.
 */
default: boolean, 
/**
 * The program's icon as base64 PNG.
 */
icon: string | null, };

export type FileApplications = { applications: Array<FileApplication>, };

export type PickedFolder = { path: string | null, };

export type FileList = { 
/**
 * `/`-separated paths relative to the project folder, sorted.
 */
files: Array<string>, 
/**
 * True when the project has more files than were listed.
 */
truncated: boolean, };

export type EntryKind = "file" | "directory" | "other";

export type DirectoryEntry = { name: string, kind: EntryKind, };

export type DirectoryListing = { entries: Array<DirectoryEntry>, 
/**
 * True when the folder has more entries than were listed.
 */
truncated: boolean, };

export type FileContent = { path: string, content: string, };

export type PdfPageSize = { width: number, height: number, };

export type PdfDocument = { pages: Array<PdfPageSize>, 
/**
 * Fonts an office file asked for that this computer lacks, so the
 * pages may not look as their author saw them.
 */
missing_fonts: Array<string>, };

export type SheetTable = { 
/**
 * Every sheet's name, in the workbook's order; one for CSV.
 */
sheets: Array<string>, 
/**
 * The sheet shown.
 */
sheet: string, rows: Array<Array<string>>, 
/**
 * True when rows or columns past the limit were left out.
 */
truncated: boolean, };

export type KeySource = "settings" | "environment";

export type ProviderKeyStatus = { provider: string, name: string, 
/**
 * One line on what the provider offers.
 */
description: string, 
/**
 * The key's last four characters, when one is set.
 */
hint: string | null, source: KeySource | null, 
/**
 * The environment variable that can hold this provider's key; empty for
 * a custom provider.
 */
env_var: string, 
/**
 * True for a provider the user added.
 */
custom: boolean, 
/**
 * The base URL the user set, if any.
 */
base_url: string | null, 
/**
 * The base URL used when the user sets none.
 */
default_base_url: string, 
/**
 * The model list the user set, if any.
 */
models: Array<ProviderModel> | null, 
/**
 * The models offered when the user sets none.
 */
default_models: Array<ProviderModel>, 
/**
 * Whether the key is good, as of the last save or key test. `None` when
 * there is no key, or a key from the environment has not been tested.
 */
key_valid: boolean | null, };

export type OllamaStatus = { base_url: string, 
/**
 * False when Ollama did not answer at `base_url`.
 */
reachable: boolean, 
/**
 * The models pulled into Ollama, as the model picker lists them.
 */
models: Array<string>, };

export type ApiKeyScope = "models" | "chat" | "mcp";

export type ApiKey = { id: string, name: string, 
/**
 * The key's first characters, to tell keys apart.
 */
prefix: string, scopes: Array<ApiKeyScope>, 
/**
 * Requests allowed per minute.
 */
rate_limit_per_minute: number, 
/**
 * Milliseconds since the Unix epoch.
 */
created_at: number, last_used_at: number | null, };

export type CreateApiKeyRequest = { name: string, scopes: Array<ApiKeyScope>, rate_limit_per_minute: number, };

export type CreatedApiKey = { key: string, record: ApiKey, };

export type UpdateOllamaRequest = { base_url: string, };

export type ApiProtocol = "openai_chat" | "openai_responses" | "anthropic_messages";

export type FetchCustomModelsRequest = { base_url: string, protocol: ApiProtocol, key: string, };

export type AddCustomProviderRequest = { id: string, name: string, base_url: string, protocol: ApiProtocol, key: string, 
/**
 * The models to offer, the default first.
 */
models: Array<ProviderModel>, };

export type ProviderKeyTest = { ok: boolean, 
/**
 * Why the test failed, in the provider's words where it gave a reason.
 */
message: string | null, };

export type ProviderModel = { id: string, name: string, 
/**
 * How many tokens the model's context holds, as saved before `details`
 * existed; a fetched model list fills `details` instead.
 */
context_window?: number, 
/**
 * The figures the provider's model list reported, each with its source.
 */
details?: ModelDetails, };

export type SetProviderCustomizationRequest = { base_url: string | null, models: Array<ProviderModel> | null, key?: string, };

export type FetchModelsRequest = { base_url: string | null, key: string | null, };

export type SetProviderKeyRequest = { key: string, };

export type GitHubConnection = { connected: boolean, 
/**
 * The connected account's login.
 */
login: string | null, };

export type GitLabConnection = { connected: boolean, 
/**
 * The connected account's username.
 */
username: string | null, 
/**
 * The GitLab address, such as `https://gitlab.com`.
 */
url: string, };

export type ConnectGitLabRequest = { token: string, url: string | null, };

export type ConnectGitHubRequest = { token: string, };

export type GitStatus = { 
/**
 * The current branch, or the short commit when `detached`; `None`
 * only when git cannot tell.
 */
branch: string | null, detached: boolean, 
/**
 * Files with staged changes.
 */
staged: number, 
/**
 * Files with changes not staged, including new files.
 */
changed: number, };

export type CreateBranchRequest = { name: string, };

export type CommitRequest = { message: string, };

export type CommitResult = { 
/**
 * The short commit id.
 */
sha: string, 
/**
 * The first line of the message.
 */
summary: string, };

export type PushResult = { remote: string, 
/**
 * The remote's URL, as git knows it.
 */
url: string, branch: string, };

export type WorkingChange = { 
/**
 * `/`-separated, relative to the folder.
 */
path: string, 
/**
 * Some of its changes are staged.
 */
staged: boolean, 
/**
 * Some of its changes are not staged, or it is a new file.
 */
unstaged: boolean, 
/**
 * Git does not track it yet.
 */
untracked: boolean, 
/**
 * Unified diff of the file against the last commit; empty for a file
 * git cannot show as text.
 */
diff: string, additions: number, deletions: number, };

export type StageRequest = { path: string, staged: boolean, };

export type DiscardRequest = { path: string, };

export type SaveFileRequest = { path: string, content: string, };

export type SearchMatch = { path: string, 
/**
 * 1-based.
 */
line: number, 
/**
 * The line, cut to a readable length.
 */
text: string, 
/**
 * The workspace repository the file is in, by name, when it is not the
 * project's own folder (#502).
 */
repository?: string, };

export type SetWorkspaceRequest = { repository_ids: Array<string>, };

export type ExecutionBackend = { 
/**
 * The Docker image commands run in; `None` for the local sandbox.
 */
docker_image: string | null, 
/**
 * Whether a Docker daemon answers on this host.
 */
docker_available: boolean, };

export type SetExecutionBackendRequest = { docker_image: string | null, };

export type SearchResults = { matches: Array<SearchMatch>, 
/**
 * True when more lines matched than were listed.
 */
truncated: boolean, };

export type CommitMessageDraft = { message: string, };

export type PullRequestResult = { 
/**
 * Its page on GitHub.
 */
url: string, number: number, };

export type PullRequestState = "open" | "draft" | "merged" | "closed";

export type SessionPullRequest = { number: number, 
/**
 * Its page on GitHub.
 */
url: string, title: string, state: PullRequestState, };

export type TerminalShell = { 
/**
 * The executable's name, as a tab shows it.
 */
name: string, path: string, };

export type TerminalShells = { shells: Array<TerminalShell>, };

export type TerminalInput = { "type": "input", data: string, } | { "type": "resize", cols: number, rows: number, };

export type TerminalNotice = { "type": "exit" };

export type ApiError = { error: string, 
/**
 * A stable name for the failure, such as `session_not_found`.
 */
code?: string, 
/**
 * Values the localized text fills in, such as a file's path.
 */
params?: { [key in string]: string }, };

export type ApprovalKind = "edit" | "command" | "skill" | "browser_tab" | "web_fetch";

export type PackageEcosystem = "npm" | "cargo" | "pypi";

export type WebFetchMode = "any_site" | "allowed_only";

export type WebFetchPolicy = { mode: WebFetchMode, allow: Array<string>, deny: Array<string>, ask: Array<string>, 
/**
 * How long a fetched page is kept; zero keeps nothing.
 */
cache_minutes: number, 
/**
 * The most kilobytes read from one page.
 */
max_kb: number, };

export type WebFetchOutcome = "fetched" | "cached" | "blocked" | "declined" | "failed";

export type WebFetchRecord = { 
/**
 * When, in milliseconds since the epoch.
 */
at: number, session_id: string, url: string, outcome: WebFetchOutcome, };

export type PackageConcern = { "kind": "flagged" } | { "kind": "looks_like", popular: string, } | { "kind": "install_script" };

export type PackageWarning = { ecosystem: PackageEcosystem, package: string, concern: PackageConcern, };

export type ApprovalDecision = "approve" | "deny" | "always_allow";

export type ImageAttachment = { 
/**
 * The file's name, such as `mockup.png`.
 */
name: string, 
/**
 * `image/png`, `image/jpeg`, `image/gif` or `image/webp`.
 */
media_type: string, 
/**
 * The image's bytes, base64-encoded.
 */
data: string, };

export type ImageInfo = { name: string, media_type: string, 
/**
 * The image's size in bytes.
 */
bytes: number, };

export type ClientMessage = { "type": "send_message", session_id: string, text: string, 
/**
 * False sends the message as a quick answer: the turn offers the
 * model no tools (PRD §6.2 Chats).
 */
tools?: boolean, 
/**
 * A skill the user ran by name: its instructions go with the
 * message (PRD §6.1 Skills). `text` may then be empty.
 */
skill?: string, 
/**
 * Images attached to the message; they reach the model as image
 * parts (PRD §6.1 Image input). `text` may then be empty.
 */
images?: Array<ImageAttachment>, } | { "type": "interrupt", session_id: string, } | { "type": "revert_all", session_id: string, } | { "type": "answer_approval", session_id: string, call_id: string, decision: ApprovalDecision, 
/**
 * For a drafted skill, the folder to save it to: `user` or
 * `project`; the card's default when absent.
 */
skill_folder?: SkillSource, } | { "type": "answer_question", session_id: string, call_id: string, answers: Array<QuestionAnswer>, } | { "type": "browser_attach", session_id: string, } | { "type": "browser_detach", session_id: string, } | { "type": "browser_control", session_id: string, action: BrowserControlAction, } | { "type": "browser_input", session_id: string, input: BrowserInput, };

export type BrowserControlAction = "take" | "hand_back";

export type BrowserInput = { "kind": "mouse", event: MouseEventKind, x: number, y: number, width: number, height: number, button: MouseButton, 
/**
 * 1 for a click, 2 for a double click.
 */
click_count: number, 
/**
 * How far a wheel event scrolls, in the frame's pixels.
 */
delta_x: number, delta_y: number, 
/**
 * Alt 1, Ctrl 2, Meta 4, Shift 8, as the DevTools Protocol counts
 * them.
 */
modifiers: number, } | { "kind": "key", event: KeyEventKind, 
/**
 * The key's value, such as `a` or `Enter`.
 */
key: string, 
/**
 * The physical key, such as `KeyA`.
 */
code: string, 
/**
 * The text the key types, if any.
 */
text?: string, 
/**
 * The Windows virtual key code, such as 13 for Enter.
 */
key_code: number, modifiers: number, };

export type MouseEventKind = "down" | "up" | "move" | "wheel";

export type MouseButton = "none" | "left" | "middle" | "right";

export type KeyEventKind = "down" | "up";

export type ServerMessage = { "type": "browser_frame", session_id: string, 
/**
 * The page's address.
 */
url: string, 
/**
 * The frame as a base64-encoded JPEG.
 */
data: string, } | { "type": "inbox_event", event: InboxEvent, } | { "type": "interface_changed", preferences: InterfacePreferences, };

export type OutputStream = "stdout" | "stderr";

export type SandboxInfo = { 
/**
 * `sandbox-exec`, `bubblewrap`, `none` or `unavailable`.
 */
name: string, 
/**
 * True when commands are confined.
 */
active: boolean, 
/**
 * Folders commands may write to.
 */
writable: Array<string>, network: boolean, 
/**
 * Why commands cannot run, when the sandbox is unavailable.
 */
problem: string | null, 
/**
 * True when the agent's browser tools work in tabs of the user's own
 * browser (PRD §6.1 Browser); off by default.
 */
use_my_browser: boolean, };

export type Usage = { input: number, output: number, cache_read: number, cache_write: number, };

export type TurnEndReason = { "kind": "completed" } | { "kind": "interrupted" } | { "kind": "error", code: string, message: string, };

export type MessageSource = "human" | "steering";

export type ToolSchema = { name: string, description: string, 
/**
 * The JSON Schema of its arguments.
 */
parameters: JsonValue, };

export type HeaderReason = "first" | "model_changed" | "tools_changed";

export type ModelRef = { provider: string, model: string, };

export type TitleSource = "first_message" | "user";

export type CompactionTrigger = "manual" | "auto";

export type FileChange = { path: string, diff: string, additions: number, deletions: number, };

export type SessionStats = { turns: number, 
/**
 * Model requests that settled.
 */
steps: number, 
/**
 * Steps whose provider reported the tokens they used; with steps but
 * none of these, the provider reports no usage.
 */
usage_steps: number, 
/**
 * Summed token usage over every step and summary request that
 * reported it.
 */
usage: Usage, 
/**
 * Summed time from each step's start to its settled reply.
 */
model_ms: number, 
/**
 * Summed time tool calls ran.
 */
tool_ms: number, 
/**
 * Summed time to the first token, over `ttft_steps` steps.
 */
ttft_ms: number, ttft_steps: number, 
/**
 * Summed generation time and output tokens over steps that report
 * both, for the output speed.
 */
decode_ms: number, decode_tokens: number, 
/**
 * The prompt size of the latest request: its input, cache reads and
 * cache writes; after a compaction, the summary's size until the next
 * request.
 */
last_context_tokens: number, 
/**
 * The latest request's model context window, when known.
 */
context_window: number | null, 
/**
 * What the reported usage would cost at each model's prices, in
 * millionths of a US dollar: an estimate. `None` when no usage was
 * reported or a price the usage needs is unknown.
 */
estimated_cost: number | null, };

export type Question = { 
/**
 * Stable id, echoed in the answer.
 */
id: string, question: string, 
/**
 * A short heading such as "Confirm".
 */
header: string | null, options: Array<QuestionOption>, 
/**
 * Whether the user may pick more than one option.
 */
multi_select: boolean, };

export type QuestionOption = { label: string, description: string | null, };

export type QuestionAnswer = { id: string, selected: Array<string>, custom?: string, };

export type TodoItem = { content: string, status: TodoStatus, };

export type TodoStatus = "pending" | "in_progress" | "completed";

export type SkillSource = "project" | "user" | "built_in";

export type Skill = { 
/**
 * Names the skill in `/api/skills/{id}`: its source, its project for
 * a project skill, and its name.
 */
id: string, name: string, description: string, source: SkillSource, 
/**
 * The skill's folder.
 */
path: string, enabled: boolean, 
/**
 * The project a project skill belongs to, and its name.
 */
project_id: string | null, project: string | null, };

export type SetSkillEnabledRequest = { enabled: boolean, };

export type ExtensionState = "starting" | "ready" | "failed";

export type ExtensionToolInfo = { 
/**
 * The extension's own name for it.
 */
name: string, 
/**
 * The name the agent sees, such as `mcp__docs__search`.
 */
offered_as: string, description: string, };

export type McpTransport = { "type": "stdio", command: string, args: Array<string>, } | { "type": "http", url: string, };

export type McpSecretInput = { name: string, 
/**
 * The value; `None` keeps the one saved under this name.
 */
value: string | null, };

export type SaveMcpServerRequest = { name: string, transport: McpTransport, secrets: Array<McpSecretInput>, };

export type McpSecret = { name: string, hint: string, };

export type McpServer = { id: string, name: string, transport: McpTransport, secrets: Array<McpSecret>, state: ExtensionState, 
/**
 * Why it failed. Beside `ready`, why the last start failed while the
 * earlier connection stays in use.
 */
error: string | null, tools: Array<ExtensionToolInfo>, };

export type Plugin = { 
/**
 * Its folder's name, which names its tools (`plugin__<id>__<tool>`).
 */
id: string, name: string, description: string, 
/**
 * Its folder.
 */
path: string, 
/**
 * `ready` when it loaded, `failed` when it did not.
 */
state: ExtensionState, 
/**
 * Why it failed to load.
 */
error: string | null, tools: Array<ExtensionToolInfo>, 
/**
 * The model providers it adds.
 */
providers: Array<PluginProvider>, 
/**
 * What its package manifest says it may do; its hooks get no more
 * (#525).
 */
permissions: Array<string>, 
/**
 * `id@version` when it carries a package manifest.
 */
package: string | null, 
/**
 * How many hooks it runs around tool calls.
 */
hooks: number, };

export type PluginProvider = { 
/**
 * The id it is registered under (`plugin__<plugin>__<provider>`).
 */
id: string, name: string, 
/**
 * Its models' names.
 */
models: Array<string>, };

export type PluginList = { folder: string, plugins: Array<Plugin>, };

export type GrantState = "asked" | "granted" | "denied";

export type PackagePermission = { 
/**
 * Such as `network` or `fs.read`.
 */
name: string, state: GrantState, };

export type InstalledPackage = { id: string, name: string, version: string, description: string, capabilities: Array<string>, permissions: Array<PackagePermission>, 
/**
 * The user has not switched it off.
 */
enabled: boolean, 
/**
 * Switched on with every permission granted, so its capabilities are
 * registered.
 */
loaded: boolean, };

export type PackageList = { packages: Array<InstalledPackage>, };

export type EnableRequest = { enabled: boolean, };

export type NetworkAccess = "loopback" | "lan";

export type PairingStatus = { 
/**
 * The address another device opens to pair; it carries a one-time
 * code.
 */
link: string, 
/**
 * When the code in `link` stops working, in milliseconds since the
 * Unix epoch.
 */
expires_at: bigint, network: NetworkAccess, 
/**
 * The addresses the host listens on, such as `http://127.0.0.1:3000`.
 */
addresses: Array<string>, 
/**
 * How many devices are paired and not revoked.
 */
devices: number, };

export type NetworkRequest = { network: NetworkAccess, };

export type PairRequest = { code: string, 
/**
 * What the user calls the device, such as `Ana's phone`.
 */
name: string, 
/**
 * The kind of device, such as `android`, `web` or `extension`.
 */
platform?: string, };

export type RemotePolicy = "ask_for_changes" | "always_allow";

export type DeviceAccess = { capabilities: Array<RemoteCapability>, policy: RemotePolicy, };

export type RemoteApproval = { id: string, device_id: string, device_name: string, method: string, path: string, 
/**
 * When it asked, in milliseconds since the Unix epoch.
 */
requested_at: bigint, 
/**
 * When the request gives up and is refused.
 */
expires_at: bigint, };

export type ApprovalAnswer = { approve: boolean, };

export type RemoteAuditEntry = { device_id: string, 
/**
 * The device's name now; empty when it is no longer known.
 */
device_name: string, method: string, path: string, 
/**
 * The HTTP status the host answered with.
 */
status: number, 
/**
 * Milliseconds since the Unix epoch.
 */
at: bigint, };

export type RemoteControlStatus = { devices: Array<DeviceInfo>, pending: Array<RemoteApproval>, 
/**
 * Newest first.
 */
audit: Array<RemoteAuditEntry>, 
/**
 * How many devices are connected right now.
 */
active: number, };

export type RuleText = { text: string, enabled: boolean, 
/**
 * Where the file is on this machine.
 */
path: string, };

export type ProjectRules = { project_id: string, name: string, 
/**
 * Where the file is on this machine.
 */
path: string, 
/**
 * Empty when the repository has no `AGENTS.md` yet.
 */
text: string, enabled: boolean, };

export type MemorySettings = { 
/**
 * Whether the agent suggests keeping a lasting preference.
 */
nudges: boolean, 
/**
 * How many days memory entries are kept, 1 to 3650.
 */
retention_days: number, };

export type ImpactSettings = { 
/**
 * Editing a file imported by more files than this first lists them;
 * 0 turns the check off.
 */
threshold: number, };

export type ModelStat = { provider: string, model: string, 
/**
 * Whether it runs on this computer, through Ollama.
 */
local: boolean, calls: number, input: number, output: number, cache_read: number, cache_write: number, 
/**
 * Mean step start to the settled reply, over the calls that measured it.
 */
avg_latency_ms: number | null, 
/**
 * Mean step start to the first streamed token.
 */
avg_first_token_ms: number | null, };

export type ModelStats = { days: number, models: Array<ModelStat>, };

export type Widget = { "kind": "calculator", expression: string, result: string, } | { "kind": "weather", location: string, temperature_c: number, condition: string, } | { "kind": "stock", symbol: string, price: number, change_percent: number | null, } | { "kind": "unavailable", widget: string, };

export type WidgetSettings = { 
/**
 * Whether weather comes from Open-Meteo, which needs no key.
 */
weather: boolean, 
/**
 * The end of the saved Alpha Vantage key for stock prices, when one
 * is saved.
 */
stock_key_hint: string | null, };

export type SaveWidgetSettings = { weather: boolean, 
/**
 * A new Alpha Vantage key; an empty one removes the saved key, and
 * none keeps it.
 */
stock_api_key: string | null, };

export type SearchEngine = { name: string, 
/**
 * The bang that picks it in a query, such as `go` for `!go`.
 */
shortcut: string, 
/**
 * The SearXNG categories it answers, such as `general` or `images`.
 */
categories: Array<string>, 
/**
 * Whether searches use it, after the user's choice.
 */
enabled: boolean, 
/**
 * True when the user's choice differs from the instance's default.
 */
changed: boolean, };

export type SearchEngines = { 
/**
 * The instance's address; `None` when none is set.
 */
url?: string, engines: Array<SearchEngine>, 
/**
 * Why the engines couldn't be read, when the instance didn't answer.
 */
problem?: string, };

export type SaveSearchInstance = { url: string, };

export type SetSearchEngine = { enabled: boolean, };

export type MediaKind = "images" | "videos";

export type MediaHit = { title: string, 
/**
 * The page the picture or video is on.
 */
url: string, 
/**
 * The small picture the gallery shows, when the engine gave one.
 */
thumbnail?: string, 
/**
 * The full picture, for images.
 */
image?: string, engine: string, };

export type MediaResults = { hits: Array<MediaHit>, };

export type SearchHistoryEntry = { id: number, 
/**
 * The chat it ran in, while that chat exists.
 */
session_id?: string, query: string, 
/**
 * `web`, `images` or `videos`.
 */
kind: string, 
/**
 * When it ran, in milliseconds since 1970.
 */
at: number, };

export type DiscoverTopic = { id: string, name: string, 
/**
 * When its items were last fetched, in milliseconds since 1970.
 */
fetched_at?: number, };

export type DiscoverItem = { id: string, topic_id: string, title: string, url: string, snippet: string, engine: string, thumbnail?: string, };

export type DiscoverFeed = { topics: Array<DiscoverTopic>, items: Array<DiscoverItem>, };

export type AddDiscoverTopic = { name: string, };

export type DiscoverChat = { prompt: string, };

export type ArtifactToolCall = { 
/**
 * The tool's name as the agent sees it, such as `mcp__weather__now`.
 */
tool: string, input: unknown, };

export type ArtifactToolResult = { output: string, is_error: boolean, };

export type ArtifactToolGrant = { tool: string, granted_at: bigint, };

export type ArtifactToolAudit = { tool: string, 
/**
 * `false` when it was refused because the tool was not allowed.
 */
allowed: boolean, is_error: boolean, created_at: bigint, };

export type ArtifactTools = { granted: Array<ArtifactToolGrant>, 
/**
 * The most recent calls, newest first.
 */
calls: Array<ArtifactToolAudit>, };

export type RulesSettings = { global: RuleText, preferences: RuleText, 
/**
 * Recently opened repositories, newest first.
 */
projects: Array<ProjectRules>, memory: MemorySettings, impact: ImpactSettings, };

export type SaveRule = { text: string, enabled: boolean, };

export type MemoryEntry = { id: string, text: string, 
/**
 * The session that saved it; `None` when the user added it.
 */
session_id: string | null, created_at: bigint, updated_at: bigint, };

export type SaveMemoryEntry = { text: string, };

export type BackupSchedule = "off" | "daily" | "weekly";

export type BackupSettings = { 
/**
 * The folder on the host, `None` until one is chosen.
 */
folder: string | null, schedule: BackupSchedule, 
/**
 * How many scheduled and manual backups the folder keeps.
 */
keep: number, 
/**
 * Whether a passphrase is saved for scheduled backups. The passphrase
 * itself never leaves the host.
 */
has_passphrase: boolean, 
/**
 * S3-compatible storage the backups also go to, when turned on.
 */
s3: S3Settings, };

export type S3Settings = { enabled: boolean, 
/**
 * `https://…`; `http` only to this machine.
 */
endpoint: string, region: string, bucket: string, 
/**
 * Where in the bucket backups go, ending in `/` when set.
 */
prefix: string, 
/**
 * `host/bucket/key` rather than `bucket.host/key`.
 */
path_style: boolean, 
/**
 * Whether an access key and secret key are saved.
 */
has_keys: boolean, };

export type SaveS3Settings = { enabled: boolean, endpoint: string, region: string, bucket: string, prefix: string, path_style: boolean, 
/**
 * `None` keeps the saved key, an empty one removes it.
 */
access_key: string | null, 
/**
 * `None` keeps the saved key, an empty one removes it.
 */
secret_key: string | null, };

export type BackupEntry = { name: string, path: string, size: bigint, 
/**
 * Unix milliseconds.
 */
modified: bigint, };

export type BackupInfo = { format: number, 
/**
 * Unix milliseconds.
 */
created_at: bigint, app_version: string, };

export type BackupState = { settings: BackupSettings, 
/**
 * When the last backup finished, Unix milliseconds.
 */
last_at: bigint | null, 
/**
 * Why the last backup failed, when it did.
 */
last_error: string | null, 
/**
 * Whether a backup is being written now.
 */
running: boolean, 
/**
 * The backups in the folder, newest first.
 */
files: Array<BackupEntry>, 
/**
 * The backups in S3-compatible storage, newest first. Each entry's
 * `path` is its key in the bucket.
 */
remote: Array<BackupEntry>, 
/**
 * Why the storage could not be listed, when it could not.
 */
remote_error: string | null, 
/**
 * A restore that waits for the next start.
 */
pending: BackupInfo | null, };

export type SaveBackupSettings = { folder: string | null, schedule: BackupSchedule, keep: number, 
/**
 * `None` keeps the saved passphrase, an empty one removes it.
 */
passphrase: string | null, };

export type RunBackup = { passphrase: string | null, };

export type OpenBackup = { path: string, passphrase: string, 
/**
 * Must be true to restore, so a restore is never a side effect.
 */
confirm: boolean, 
/**
 * `path` is a key in S3-compatible storage, not a file on the host.
 */
remote: boolean, };

export type ExportFile = { name: string, 
/**
 * Where it is on this machine.
 */
path: string, size: number, 
/**
 * Unix milliseconds.
 */
created_at: number, };

export type ExportCounts = { chats: number, projects: number, settings: number, secrets_redacted: number, };

export type ExportState = { files: Array<ExportFile>, };

export type ExportResult = { file: ExportFile, counts: ExportCounts, };

export type SearchKind = "chat" | "session" | "project" | "work_item" | "artifact" | "message";

export type SearchHit = { kind: SearchKind, id: string, title: string, 
/**
 * What it belongs to, such as a session's project.
 */
detail: string | null, 
/**
 * The app path that opens it.
 */
path: string, 
/**
 * Higher is a better match.
 */
score: number, 
/**
 * Unix milliseconds of its last activity.
 */
updated_at: number, 
/**
 * For a [`SearchKind::Message`] hit, the words around the match.
 */
excerpt: Array<ExcerptPart>, };

export type ExcerptPart = { text: string, hit: boolean, };

export type SearchGroup = { kind: SearchKind, hits: Array<SearchHit>, };

export type PaletteResults = { groups: Array<SearchGroup>, };

export type PairedDevice = { device_id: string, token: string, };

export type DeviceInfo = { id: string, name: string, 
/**
 * The kind of device; empty when it did not say.
 */
platform: string, 
/**
 * When it paired, in milliseconds since the Unix epoch.
 */
created_at: bigint, 
/**
 * When it last reached the host, if ever.
 */
last_seen: bigint | null, 
/**
 * When it was revoked; a revoked device's token no longer works.
 */
revoked_at: bigint | null, 
/**
 * What it may do here; nothing for a new device.
 */
capabilities: Array<RemoteCapability>, 
/**
 * How its changes are approved.
 */
policy: RemotePolicy, };

export type DeviceList = { devices: Array<DeviceInfo>, };

export type RenameDevice = { name: string, };

export type RemoteCapability = "chat" | "workbench_view" | "workbench_control" | "terminal" | "file_operations" | "bot_approvals" | "usage";

export type GrantRequest = { granted: boolean, };

export type ReloadedExtensions = { mcp_servers: Array<McpServer>, plugins: PluginList, };

export type SkillVersion = { id: string, 
/**
 * Milliseconds since the Unix epoch.
 */
saved_at: number, 
/**
 * The session whose agent saved it, and its title; absent for the
 * skill as it was before its first saved change, and for a restore.
 */
session_id: string | null, session_title: string | null, 
/**
 * The version this one restored, when the user restored one.
 */
restored_from: string | null, };

export type SkillVersionFile = { 
/**
 * Inside the skill's folder, e.g. `SKILL.md`.
 */
path: string, content: string, };

export type SkillVersionDetail = { version: SkillVersion, files: Array<SkillVersionFile>, 
/**
 * The version the diff starts from; absent when the diff shows every
 * file as added.
 */
compared_with: string | null, diff: string, };

export type ProjectAgent = { name: string, description: string, 
/**
 * The tools the agent may use, by name; `None` lets it use every
 * tool the session has.
 */
tools: Array<string> | null, 
/**
 * The agent's file, relative to the project folder.
 */
path: string, };

export type AgentProblem = { 
/**
 * The file, relative to the project folder.
 */
path: string, error: string, };

export type ProjectAgents = { agents: Array<ProjectAgent>, problems: Array<AgentProblem>, };

export type SetSessionAgentRequest = { agent: string | null, };

export type SessionEvent = { "type": "session_started", session_id: string, cwd: string, provider: string, model: string, approval_mode: ApprovalMode, sandbox: SandboxInfo | null, } | { "type": "user_message", session_id: string, text: string, 
/**
 * How it reached the agent; `human` in logs written before ADR 0012.
 */
source: MessageSource, 
/**
 * The images attached to it, by name (PRD §6.1 Image input).
 */
images?: Array<ImageInfo>, } | { "type": "request_header", session_id: string, provider: string, model: string, max_tokens: number | null, tools: Array<ToolSchema>, reason: HeaderReason, } | { "type": "request_context", session_id: string, provider: string, model: string, context_window: number | null, } | { "type": "system_prompt", session_id: string, text: string, } | { "type": "model_changed", session_id: string, from: ModelRef | null, to: ModelRef, } | { "type": "session_title", session_id: string, title: string, source: TitleSource, } | { "type": "turn_started", session_id: string, turn: number, 
/**
 * The turn answers with no tools, as the user asked (PRD §6.2
 * Chats); absent for an ordinary turn.
 */
quick_answer?: boolean, 
/**
 * The project agent the turn runs as (PRD §6.2 Composer); absent
 * for the default agent.
 */
agent?: string, 
/**
 * The chat's search mode for this answer (issue #465); absent
 * outside chats.
 */
search_mode?: SearchMode, } | { "type": "step_started", session_id: string, turn: number, step: number, } | { "type": "step_ended", session_id: string, turn: number, step: number, 
/**
 * Token usage the provider reported; `None` when it reported none.
 */
usage: Usage | null, 
/**
 * Step start to the first streamed delta.
 */
first_token_ms: number | null, 
/**
 * First streamed delta to the settled reply.
 */
generation_ms: number | null, } | { "type": "reasoning_delta", session_id: string, turn: number, step: number, chunk: string, } | { "type": "assistant_message", session_id: string, turn: number, step: number, content: Array<JsonValue>, provider: string, model: string, usage: Usage | null, } | { "type": "assistant_attempt", session_id: string, turn: number, step: number, error: string, } | { "type": "follow_ups", session_id: string, 
/**
 * The turn whose answer they follow.
 */
turn: number, questions: Array<string>, 
/**
 * Tokens the suggestion request used; `None` when not reported.
 */
usage: Usage | null, } | { "type": "compacted", session_id: string, trigger: CompactionTrigger, summary: string, 
/**
 * Tokens the summary request used; `None` when not reported.
 */
usage: Usage | null, 
/**
 * About how many tokens the conversation held before and after
 * the summary replaced it; `None` in logs written before them.
 */
tokens_before?: number | null, tokens_after?: number | null, } | { "type": "message_undone", session_id: string, } | { "type": "turn_ended", session_id: string, turn: number, reason: TurnEndReason, } | { "type": "output", session_id: string, chunk: string, } | { "type": "tool_call", session_id: string, call_id: string, name: string, args: JsonValue, 
/**
 * The turn and step that made the call; 0 in logs written before
 * ADR 0012.
 */
turn: number, step: number, } | { "type": "tool_output", session_id: string, call_id: string, stream: OutputStream, text: string, } | { "type": "tool_result", session_id: string, call_id: string, output: string, is_error: boolean, 
/**
 * The exit code of a shell command; `None` for other tools and
 * for a command that did not exit normally.
 */
exit_code: number | null, 
/**
 * Structured details of the result for the UI, such as the line
 * numbers of a read; `None` for failures and older logs.
 */
meta: JsonValue | null, 
/**
 * When the tool started and finished running, in milliseconds
 * since the Unix epoch; 0 in logs written before ADR 0012.
 */
started_at: number, ended_at: number, } | { "type": "helper_tool_call", session_id: string, helper_call_id: string, 
/**
 * The helper's name in this session, such as "Helper 2".
 */
helper: string, call_id: string, name: string, args: JsonValue, turn: number, step: number, 
/**
 * The helper's own step that made the call.
 */
helper_step: number, } | { "type": "helper_tool_result", session_id: string, helper_call_id: string, helper: string, call_id: string, output: string, is_error: boolean, exit_code: number | null, started_at: number, ended_at: number, } | { "type": "file_changed", session_id: string, path: string, diff: string, additions: number, deletions: number, } | { "type": "changes_reverted", session_id: string, paths: Array<string>, } | { "type": "error", session_id: string, message: string, } | { "type": "done", session_id: string, } | { "type": "interrupted", session_id: string, } | { "type": "approval_mode_changed", session_id: string, mode: ApprovalMode, } | { "type": "work_mode_changed", session_id: string, mode: WorkMode, } | { "type": "checkpoint_created", session_id: string, checkpoint: Checkpoint, } | { "type": "checkpoint_restored", session_id: string, number: number, saved: number, } | { "type": "approval_requested", session_id: string, call_id: string, kind: ApprovalKind, command: string | null, path: string | null, diff: string | null, 
/**
 * The skills folders a drafted skill may be saved to, the default
 * first; empty for any other approval.
 */
skill_folders?: Array<SkillSource>, 
/**
 * For a skill, true when the draft updates an existing skill, in
 * its own folder, rather than creating one.
 */
skill_update?: boolean, 
/**
 * For a command, the packages it installs that the supply chain
 * check flagged. Any warning makes the card show in every
 * approval mode.
 */
package_warnings?: Array<PackageWarning>, } | { "type": "approval_resolved", session_id: string, call_id: string, decision: ApprovalDecision, } | { "type": "sandbox_changed", session_id: string, sandbox: SandboxInfo, } | { "type": "todos_updated", session_id: string, call_id: string, todos: Array<TodoItem>, } | { "type": "preview_opened", session_id: string, call_id: string, port: number, path: string, } | { "type": "artifact_published", session_id: string, call_id: string, artifact_id: string, title: string, version: number, url: string, } | { "type": "browser_control_taken", session_id: string, } | { "type": "browser_control_returned", session_id: string, } | { "type": "question_asked", session_id: string, call_id: string, questions: Array<Question>, } | { "type": "question_answered", session_id: string, call_id: string, answers: Array<QuestionAnswer> | null, } | { "type": "model_queued", session_id: string, position: number | null, } | { "type": "skill_loaded", session_id: string, name: string, source: SkillSource, 
/**
 * The skill's folder.
 */
path: string, 
/**
 * The `skill_load` call that loaded it; absent when the user ran it.
 */
call_id?: string, };

export type SessionEnvelope = { seq: number, 
/**
 * Milliseconds since the Unix epoch; 0 in logs written before
 * ADR 0012.
 */
ts: number, } & ({ "type": "session_started", session_id: string, cwd: string, provider: string, model: string, approval_mode: ApprovalMode, sandbox: SandboxInfo | null, } | { "type": "user_message", session_id: string, text: string, 
/**
 * How it reached the agent; `human` in logs written before ADR 0012.
 */
source: MessageSource, 
/**
 * The images attached to it, by name (PRD §6.1 Image input).
 */
images?: Array<ImageInfo>, } | { "type": "request_header", session_id: string, provider: string, model: string, max_tokens: number | null, tools: Array<ToolSchema>, reason: HeaderReason, } | { "type": "request_context", session_id: string, provider: string, model: string, context_window: number | null, } | { "type": "system_prompt", session_id: string, text: string, } | { "type": "model_changed", session_id: string, from: ModelRef | null, to: ModelRef, } | { "type": "session_title", session_id: string, title: string, source: TitleSource, } | { "type": "turn_started", session_id: string, turn: number, 
/**
 * The turn answers with no tools, as the user asked (PRD §6.2
 * Chats); absent for an ordinary turn.
 */
quick_answer?: boolean, 
/**
 * The project agent the turn runs as (PRD §6.2 Composer); absent
 * for the default agent.
 */
agent?: string, 
/**
 * The chat's search mode for this answer (issue #465); absent
 * outside chats.
 */
search_mode?: SearchMode, } | { "type": "step_started", session_id: string, turn: number, step: number, } | { "type": "step_ended", session_id: string, turn: number, step: number, 
/**
 * Token usage the provider reported; `None` when it reported none.
 */
usage: Usage | null, 
/**
 * Step start to the first streamed delta.
 */
first_token_ms: number | null, 
/**
 * First streamed delta to the settled reply.
 */
generation_ms: number | null, } | { "type": "reasoning_delta", session_id: string, turn: number, step: number, chunk: string, } | { "type": "assistant_message", session_id: string, turn: number, step: number, content: Array<JsonValue>, provider: string, model: string, usage: Usage | null, } | { "type": "assistant_attempt", session_id: string, turn: number, step: number, error: string, } | { "type": "follow_ups", session_id: string, 
/**
 * The turn whose answer they follow.
 */
turn: number, questions: Array<string>, 
/**
 * Tokens the suggestion request used; `None` when not reported.
 */
usage: Usage | null, } | { "type": "compacted", session_id: string, trigger: CompactionTrigger, summary: string, 
/**
 * Tokens the summary request used; `None` when not reported.
 */
usage: Usage | null, 
/**
 * About how many tokens the conversation held before and after
 * the summary replaced it; `None` in logs written before them.
 */
tokens_before?: number | null, tokens_after?: number | null, } | { "type": "message_undone", session_id: string, } | { "type": "turn_ended", session_id: string, turn: number, reason: TurnEndReason, } | { "type": "output", session_id: string, chunk: string, } | { "type": "tool_call", session_id: string, call_id: string, name: string, args: JsonValue, 
/**
 * The turn and step that made the call; 0 in logs written before
 * ADR 0012.
 */
turn: number, step: number, } | { "type": "tool_output", session_id: string, call_id: string, stream: OutputStream, text: string, } | { "type": "tool_result", session_id: string, call_id: string, output: string, is_error: boolean, 
/**
 * The exit code of a shell command; `None` for other tools and
 * for a command that did not exit normally.
 */
exit_code: number | null, 
/**
 * Structured details of the result for the UI, such as the line
 * numbers of a read; `None` for failures and older logs.
 */
meta: JsonValue | null, 
/**
 * When the tool started and finished running, in milliseconds
 * since the Unix epoch; 0 in logs written before ADR 0012.
 */
started_at: number, ended_at: number, } | { "type": "helper_tool_call", session_id: string, helper_call_id: string, 
/**
 * The helper's name in this session, such as "Helper 2".
 */
helper: string, call_id: string, name: string, args: JsonValue, turn: number, step: number, 
/**
 * The helper's own step that made the call.
 */
helper_step: number, } | { "type": "helper_tool_result", session_id: string, helper_call_id: string, helper: string, call_id: string, output: string, is_error: boolean, exit_code: number | null, started_at: number, ended_at: number, } | { "type": "file_changed", session_id: string, path: string, diff: string, additions: number, deletions: number, } | { "type": "changes_reverted", session_id: string, paths: Array<string>, } | { "type": "error", session_id: string, message: string, } | { "type": "done", session_id: string, } | { "type": "interrupted", session_id: string, } | { "type": "approval_mode_changed", session_id: string, mode: ApprovalMode, } | { "type": "work_mode_changed", session_id: string, mode: WorkMode, } | { "type": "checkpoint_created", session_id: string, checkpoint: Checkpoint, } | { "type": "checkpoint_restored", session_id: string, number: number, saved: number, } | { "type": "approval_requested", session_id: string, call_id: string, kind: ApprovalKind, command: string | null, path: string | null, diff: string | null, 
/**
 * The skills folders a drafted skill may be saved to, the default
 * first; empty for any other approval.
 */
skill_folders?: Array<SkillSource>, 
/**
 * For a skill, true when the draft updates an existing skill, in
 * its own folder, rather than creating one.
 */
skill_update?: boolean, 
/**
 * For a command, the packages it installs that the supply chain
 * check flagged. Any warning makes the card show in every
 * approval mode.
 */
package_warnings?: Array<PackageWarning>, } | { "type": "approval_resolved", session_id: string, call_id: string, decision: ApprovalDecision, } | { "type": "sandbox_changed", session_id: string, sandbox: SandboxInfo, } | { "type": "todos_updated", session_id: string, call_id: string, todos: Array<TodoItem>, } | { "type": "preview_opened", session_id: string, call_id: string, port: number, path: string, } | { "type": "artifact_published", session_id: string, call_id: string, artifact_id: string, title: string, version: number, url: string, } | { "type": "browser_control_taken", session_id: string, } | { "type": "browser_control_returned", session_id: string, } | { "type": "question_asked", session_id: string, call_id: string, questions: Array<Question>, } | { "type": "question_answered", session_id: string, call_id: string, answers: Array<QuestionAnswer> | null, } | { "type": "model_queued", session_id: string, position: number | null, } | { "type": "skill_loaded", session_id: string, name: string, source: SkillSource, 
/**
 * The skill's folder.
 */
path: string, 
/**
 * The `skill_load` call that loaded it; absent when the user ran it.
 */
call_id?: string, });

export type SessionTranscript = { session_id: string, 
/**
 * `None` for a chat, which has no project (PRD §6.2 Chats).
 */
project_id: string | null, title: string, 
/**
 * Milliseconds since the Unix epoch.
 */
exported_at: number, 
/**
 * True when a turn was still running: the transcript ends mid-turn.
 */
running: boolean, events: Array<SessionEnvelope>, };

export type HighlightRequest = { 
/**
 * The code, as the message shows it.
 */
code: string, 
/**
 * The fence's language, such as `rust` or `ts`.
 */
lang: string, };

export type HighlightToken = { 
/**
 * The text of the run.
 */
content: string, 
/**
 * Its colour in the light theme, as `#rrggbb`.
 */
light: string, 
/**
 * Its colour in the dark theme, as `#rrggbb`.
 */
dark: string, 
/**
 * Whether the run is italic.
 */
italic: boolean, 
/**
 * Whether the run is bold.
 */
bold: boolean, };

export type Highlighted = { lines: Array<Array<HighlightToken>> | null, };
