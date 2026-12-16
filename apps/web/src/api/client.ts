import { t } from "@/i18n";
import type {
  AddCustomProviderRequest,
  ApiError,
  ApprovalMode,
  ChatFolder,
  CommitMessageDraft,
  CommitResult,
  CreateChatFolderRequest,
  DirectoryListing,
  FetchCustomModelsRequest,
  FetchModelsRequest,
  FileApplications,
  FileChange,
  FileContent,
  FileList,
  FoundSession,
  GitHubConnection,
  GitStatus,
  McpServer,
  ModelCatalog,
  MoveToProjectRequest,
  OpenApp,
  OpenInRequest,
  OpenProjectRequest,
  PickedFolder,
  PluginList,
  Prerequisite,
  Project,
  ProjectAgents,
  ProviderKeyStatus,
  ProviderKeyTest,
  ProviderModel,
  PullRequestResult,
  PushResult,
  ReloadedExtensions,
  RenameProjectRequest,
  ReplyRating,
  SandboxInfo,
  SandboxPolicyRequest,
  SaveMcpServerRequest,
  ServerInfo,
  Session,
  SessionDefaults,
  SessionEnvelope,
  SessionModel,
  SessionPullRequest,
  SessionStats,
  SessionTranscript,
  SetApprovalModeRequest,
  SetProjectNetworkRequest,
  SetProviderCustomizationRequest,
  SetRatingRequest,
  SetSessionAgentRequest,
  SetSessionModelRequest,
  SetSkillEnabledRequest,
  Skill,
  SkillVersion,
  SkillVersionDetail,
  TerminalShells,
  TurnRating,
  UpdateChatFolderRequest,
  UpdateSessionRequest,
} from "./types";

/** A failed API call, carrying the server's message for the user. */
export class ApiRequestError extends Error {
  constructor(
    message: string,
    readonly status: number,
  ) {
    super(message);
    this.name = "ApiRequestError";
  }
}

export async function request<T>(path: string, init?: RequestInit): Promise<T> {
  let response: Response;
  try {
    response = await fetch(path, init);
  } catch {
    throw new ApiRequestError(t("api.cannotReachServer"), 0);
  }
  if (!response.ok) {
    const body = (await response.json().catch(() => null)) as ApiError | null;
    throw new ApiRequestError(
      body?.error ?? t("api.requestFailed", { status: response.status }),
      response.status,
    );
  }
  if (response.status === 204) return undefined as T;
  return (await response.json()) as T;
}

export function post<T>(path: string, body: unknown, method = "POST"): Promise<T> {
  return request<T>(path, {
    method,
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
}

/**
 * Whose folder a workspace route reads: a project, by its id, or a session's
 * own folder, such as a chat's scratch folder (PRD §6.2 Chats).
 */
export type FolderSource = string | { session: string };

/** The base of a folder source's routes. */
export function folderRoute(folder: FolderSource): string {
  return typeof folder === "string"
    ? `/api/projects/${encodeURIComponent(folder)}`
    : `/api/sessions/${encodeURIComponent(folder.session)}`;
}

export const api = {
  recentProjects: () => request<Project[]>("/api/projects"),
  allProjects: () => request<Project[]>("/api/projects?all=true"),
  openProject: (path: string) =>
    post<Project>("/api/projects", { path } satisfies OpenProjectRequest),
  getProject: (id: string) => request<Project>(`/api/projects/${encodeURIComponent(id)}`),
  /** The agents the project defines in `.agents/agents/`, and its broken agent files. */
  projectAgents: (id: string) =>
    request<ProjectAgents>(`/api/projects/${encodeURIComponent(id)}/agents`),
  renameProject: (id: string, name: string) =>
    post<Project>(
      `/api/projects/${encodeURIComponent(id)}`,
      { name } satisfies RenameProjectRequest,
      "PATCH",
    ),
  /** Allows or refuses network access in the project's sandbox for its sessions. */
  setProjectNetwork: (id: string, allow: boolean) =>
    post<Project>(
      `/api/projects/${encodeURIComponent(id)}/network`,
      { allow } satisfies SetProjectNetworkRequest,
      "PUT",
    ),
  /** Removes the project from Ingenious; its folder on disk stays. */
  deleteProject: (id: string) =>
    request<Project>(`/api/projects/${encodeURIComponent(id)}`, { method: "DELETE" }),
  /** Opens the project's folder, or one of its files, in a program on the
   * user's machine. */
  openProjectIn: (
    folder: FolderSource,
    app: OpenApp,
    path: string | null = null,
    application: string | null = null,
  ) =>
    post<Project | Session>(`${folderRoute(folder)}/open-in`, {
      app,
      path,
      application,
    } satisfies OpenInRequest),
  /** The programs that can open a project file. */
  fileApplications: (folder: FolderSource, path: string) =>
    request<FileApplications>(
      `${folderRoute(folder)}/file/applications?path=${encodeURIComponent(path)}`,
    ),
  /** Where the panel reads an Office file from, converted to a PDF. */
  officePdfUrl: (folder: FolderSource, path: string) =>
    `${folderRoute(folder)}/file/office-pdf?path=${encodeURIComponent(path)}`,
  /** Where the panel's viewers read an image, PDF or sheet from. */
  rawFileUrl: (folder: FolderSource, path: string) =>
    `${folderRoute(folder)}/file/raw?path=${encodeURIComponent(path)}`,
  /** Renames, pins or archives a session. */
  updateSession: (id: string, update: UpdateSessionRequest) =>
    post<Session>(`/api/sessions/${encodeURIComponent(id)}`, update, "PATCH"),
  /** Deletes a session permanently. Returns the deleted session. */
  deleteSession: (id: string) =>
    request<Session>(`/api/sessions/${encodeURIComponent(id)}`, { method: "DELETE" }),
  /** Turns a chat into a project; returns the session, now in that project. */
  moveToProject: (id: string, target: MoveToProjectRequest) =>
    post<Session>(`/api/sessions/${encodeURIComponent(id)}/move-to-project`, target),
  /**
   * Removes a session's own git worktree once it is done; its branch and
   * history stay. Returns the session.
   */
  removeWorktree: (id: string) =>
    request<Session>(`/api/sessions/${encodeURIComponent(id)}/worktree`, { method: "DELETE" }),
  /** Starts a new session from a copy of this one. */
  forkSession: (id: string) =>
    request<Session>(`/api/sessions/${encodeURIComponent(id)}/fork`, { method: "POST" }),
  listSessions: (projectId: string) =>
    request<Session[]>(`/api/projects/${encodeURIComponent(projectId)}/sessions`),
  /**
   * Creates a session with `model`, or the server's default without one; in
   * its own new git worktree when `worktree` is true.
   */
  createSession: (projectId: string, model?: SessionModel, { worktree = false } = {}) =>
    post<Session>(`/api/projects/${encodeURIComponent(projectId)}/sessions`, {
      ...(model ? { model } : {}),
      ...(worktree ? { worktree } : {}),
    }),
  /** Every chat, pinned ones first (PRD §6.2 Chats). */
  listChats: () => request<Session[]>("/api/chats"),
  /**
   * Starts a chat in a new scratch folder, with the server's default model;
   * in chat folder `folderId` when given, starting with its instruction.
   */
  createChat: (folderId?: string) =>
    post<Session>("/api/chats", folderId ? { folder_id: folderId } : {}),
  /** Every chat folder, by name (PRD §6.2 Chats). */
  chatFolders: () => request<ChatFolder[]>("/api/chat-folders"),
  createChatFolder: (folder: CreateChatFolderRequest) =>
    post<ChatFolder>("/api/chat-folders", folder),
  /** Renames a chat folder or changes its instruction, for chats started afterwards. */
  updateChatFolder: (id: string, update: UpdateChatFolderRequest) =>
    post<ChatFolder>(`/api/chat-folders/${encodeURIComponent(id)}`, update, "PATCH"),
  /** Adds a reference file to a chat folder, replacing one of the same name. */
  addChatFolderFile: (id: string, file: File) =>
    request<ChatFolder>(
      `/api/chat-folders/${encodeURIComponent(id)}/files/${encodeURIComponent(file.name)}`,
      { method: "PUT", body: file },
    ),
  /** Removes a reference file from a chat folder; chats already started keep their copies. */
  removeChatFolderFile: (id: string, name: string) =>
    request<ChatFolder>(
      `/api/chat-folders/${encodeURIComponent(id)}/files/${encodeURIComponent(name)}`,
      { method: "DELETE" },
    ),
  /** Deletes a chat folder; its chats stay, outside any folder. */
  deleteChatFolder: (id: string) =>
    request<void>(`/api/chat-folders/${encodeURIComponent(id)}`, { method: "DELETE" }),
  closeTerminal: (folder: FolderSource, tab: string) =>
    request<void>(`${folderRoute(folder)}/terminal?${new URLSearchParams({ tab })}`, {
      method: "DELETE",
    }),
  /** The installed shells a terminal can run, the default first. */
  terminalShells: () => request<TerminalShells>("/api/terminal/shells"),
  /** One folder's direct entries; an empty path is the project's top. */
  projectDirectory: (folder: FolderSource, path: string) =>
    request<DirectoryListing>(`${folderRoute(folder)}/directory?path=${encodeURIComponent(path)}`),
  projectFiles: (folder: FolderSource) => request<FileList>(`${folderRoute(folder)}/files`),
  projectFile: (folder: FolderSource, path: string) =>
    request<FileContent>(`${folderRoute(folder)}/file?${new URLSearchParams({ path })}`),
  createBranch: (projectId: string, name: string) =>
    post<GitStatus>(`/api/projects/${encodeURIComponent(projectId)}/git/branch`, { name }),
  commit: (projectId: string, message: string) =>
    post<CommitResult>(`/api/projects/${encodeURIComponent(projectId)}/git/commit`, { message }),
  providerKeys: () => request<ProviderKeyStatus[]>("/api/settings/providers"),
  setProviderKey: (provider: string, key: string) =>
    post<ProviderKeyStatus>(
      `/api/settings/providers/${encodeURIComponent(provider)}/key`,
      { key },
      "PUT",
    ),
  removeProviderKey: (provider: string) =>
    request<ProviderKeyStatus>(`/api/settings/providers/${encodeURIComponent(provider)}/key`, {
      method: "DELETE",
    }),
  setProviderCustomization: (provider: string, customization: SetProviderCustomizationRequest) =>
    post<ProviderKeyStatus>(
      `/api/settings/providers/${encodeURIComponent(provider)}/customization`,
      customization,
      "PUT",
    ),
  fetchProviderModels: (provider: string, form: FetchModelsRequest) =>
    post<ProviderModel[]>(
      `/api/settings/providers/${encodeURIComponent(provider)}/models/fetch`,
      form,
    ),
  fetchCustomProviderModels: (form: FetchCustomModelsRequest) =>
    post<ProviderModel[]>("/api/settings/custom-providers/models", form),
  addCustomProvider: (provider: AddCustomProviderRequest) =>
    post<ProviderKeyStatus>("/api/settings/custom-providers", provider),
  removeCustomProvider: (id: string) =>
    request<void>(`/api/settings/custom-providers/${encodeURIComponent(id)}`, {
      method: "DELETE",
    }),
  testProviderKey: (provider: string) =>
    request<ProviderKeyTest>(`/api/settings/providers/${encodeURIComponent(provider)}/key/test`, {
      method: "POST",
    }),
  serverInfo: () => request<ServerInfo>("/api/server"),
  /** Whether git runs and the agent's commands have a sandbox (PRD §6.2 Onboarding). */
  prerequisites: () => request<Prerequisite[]>("/api/prerequisites"),
  sessionDefaults: () => request<SessionDefaults>("/api/settings/defaults"),
  setSessionDefaults: (defaults: SessionDefaults) =>
    post<SessionDefaults>("/api/settings/defaults", defaults, "PUT"),
  github: () => request<GitHubConnection>("/api/settings/github"),
  connectGitHub: (token: string) =>
    post<GitHubConnection>("/api/settings/github", { token }, "PUT"),
  disconnectGitHub: () => request<GitHubConnection>("/api/settings/github", { method: "DELETE" }),
  sessionSandbox: (sessionId: string) =>
    request<SandboxInfo>(`/api/sessions/${encodeURIComponent(sessionId)}/sandbox`),
  push: (projectId: string) =>
    post<PushResult>(`/api/projects/${encodeURIComponent(projectId)}/git/push`, {}),
  draftCommitMessage: (sessionId: string) =>
    post<CommitMessageDraft>(`/api/sessions/${encodeURIComponent(sessionId)}/commit-message`, {}),
  openPullRequest: (sessionId: string) =>
    post<PullRequestResult>(`/api/sessions/${encodeURIComponent(sessionId)}/pull-request`, {}),
  /** Where the pull request opened from a session stands; `null` when none was. */
  sessionPullRequest: (sessionId: string) =>
    request<SessionPullRequest | null>(
      `/api/sessions/${encodeURIComponent(sessionId)}/pull-request`,
    ),
  /** The git status of a project's folder, or of a session's own folder. */
  gitStatus: (folder: FolderSource) => request<GitStatus>(`${folderRoute(folder)}/git/status`),
  modelCatalog: () => request<ModelCatalog>("/api/models"),
  setSessionModel: (sessionId: string, model: SessionModel) =>
    post<Session>(
      `/api/sessions/${encodeURIComponent(sessionId)}/model`,
      { model } satisfies SetSessionModelRequest,
      "PUT",
    ),
  /** Makes the session act as one of its project's agents, or the default agent for `null`. */
  setSessionAgent: (sessionId: string, agent: string | null) =>
    post<Session>(
      `/api/sessions/${encodeURIComponent(sessionId)}/agent`,
      { agent } satisfies SetSessionAgentRequest,
      "PUT",
    ),
  setApprovalMode: (sessionId: string, mode: ApprovalMode) =>
    post<Session>(
      `/api/sessions/${encodeURIComponent(sessionId)}/approval-mode`,
      { mode } satisfies SetApprovalModeRequest,
      "PUT",
    ),
  /** Sets network access, and Use my browser when given (left out, it stays as it is). */
  setSandboxPolicy: (sessionId: string, network: boolean, useMyBrowser?: boolean) =>
    post<SandboxInfo>(
      `/api/sessions/${encodeURIComponent(sessionId)}/sandbox`,
      (useMyBrowser === undefined
        ? { network }
        : { network, use_my_browser: useMyBrowser }) satisfies SandboxPolicyRequest,
      "PATCH",
    ),
  /** The turns of a session whose reply the user rated. */
  sessionRatings: (sessionId: string) =>
    request<TurnRating[]>(`/api/sessions/${encodeURIComponent(sessionId)}/ratings`),
  /** Rates a turn's reply, or clears the rating with `null`. */
  setRating: (sessionId: string, turn: number, rating: ReplyRating | null) =>
    post<TurnRating[]>(
      `/api/sessions/${encodeURIComponent(sessionId)}/ratings/${turn}`,
      { rating } satisfies SetRatingRequest,
      "PUT",
    ),
  /** A session's logged events with a sequence number above `after`. */
  sessionEvents: (sessionId: string, after = 0) =>
    request<SessionEnvelope[]>(
      `/api/sessions/${encodeURIComponent(sessionId)}/events?${new URLSearchParams({ after: String(after) })}`,
    ),
  /** A page of a session's latest logged events: at most `limit`, all
   * before sequence number `before` when given. */
  sessionEventsPage: (sessionId: string, { before, limit }: { before?: number; limit: number }) =>
    request<SessionEnvelope[]>(
      `/api/sessions/${encodeURIComponent(sessionId)}/events?${new URLSearchParams({
        ...(before === undefined ? {} : { before: String(before) }),
        limit: String(limit),
      })}`,
    ),
  /** The files the agent changed in a session, each with its latest diff. */
  sessionChanges: (sessionId: string) =>
    request<FileChange[]>(`/api/sessions/${encodeURIComponent(sessionId)}/changes`),
  /** A session's totals, folded from its whole log. */
  sessionStats: (sessionId: string) =>
    request<SessionStats>(`/api/sessions/${encodeURIComponent(sessionId)}/stats`),
  /** A session's transcript to export: its messages, tool calls and their
   * results, in order. */
  sessionTranscript: (sessionId: string) =>
    request<SessionTranscript>(`/api/sessions/${encodeURIComponent(sessionId)}/transcript`),
  /** Summarises a session's conversation so far; resolves once it is logged. */
  compactSession: (sessionId: string) =>
    post<void>(`/api/sessions/${encodeURIComponent(sessionId)}/compact`, {}),
  /** Sessions and chats whose title contains `query`, most recently active
   * first, at most `limit`. */
  searchSessions: (query: string, limit: number) =>
    request<FoundSession[]>(
      `/api/sessions/search?${new URLSearchParams({ q: query, limit: String(limit) })}`,
    ),
  /** Undoes the user's last message in a session; rejects with the reason
   * when it cannot be undone. */
  undoMessage: (sessionId: string) =>
    post<void>(`/api/sessions/${encodeURIComponent(sessionId)}/undo`, {}),
  /** The skills a session can run by name from the composer. */
  sessionSkills: (sessionId: string) =>
    request<Skill[]>(`/api/sessions/${encodeURIComponent(sessionId)}/skills`),
  /** Every installed skill, on or off, for Settings. */
  skills: () => request<Skill[]>("/api/skills"),
  /** Turns a skill on or off. */
  setSkillEnabled: (id: string, enabled: boolean) =>
    post<Skill>(
      `/api/skills/${encodeURIComponent(id)}`,
      { enabled } satisfies SetSkillEnabledRequest,
      "PATCH",
    ),
  /** Deletes a skill's folder; a built-in skill cannot be deleted. */
  deleteSkill: (id: string) =>
    request<void>(`/api/skills/${encodeURIComponent(id)}`, { method: "DELETE" }),
  /** The files in a skill's folder, `SKILL.md` first. */
  skillFiles: (id: string) => request<FileList>(`/api/skills/${encodeURIComponent(id)}/files`),
  /** One text file of a skill. */
  skillFile: (id: string, path: string) =>
    request<FileContent>(
      `/api/skills/${encodeURIComponent(id)}/file?path=${encodeURIComponent(path)}`,
    ),
  /** A skill's saved versions, oldest first; the last is current. */
  skillVersions: (id: string) =>
    request<SkillVersion[]>(`/api/skills/${encodeURIComponent(id)}/versions`),
  /** A skill version's files and its diff from `against`, by default the
   * version before it. */
  skillVersion: (id: string, version: string, against?: string) =>
    request<SkillVersionDetail>(
      `/api/skills/${encodeURIComponent(id)}/versions/${encodeURIComponent(version)}${
        against ? `?against=${encodeURIComponent(against)}` : ""
      }`,
    ),
  /** Makes a version the skill's current content, saved as a new version. */
  restoreSkillVersion: (id: string, version: string) =>
    post<SkillVersion>(
      `/api/skills/${encodeURIComponent(id)}/versions/${encodeURIComponent(version)}/restore`,
      {},
    ),
  /** Shows the OS folder dialog and resolves when the user has answered it. */
  pickFolder: () => post<PickedFolder>("/api/fs/pick-folder", {}),
  /** The MCP servers configured in Settings, each with its state and tools. */
  mcpServers: () => request<McpServer[]>("/api/settings/mcp-servers"),
  /** Adds an MCP server and resolves once it has started or failed. */
  addMcpServer: (server: SaveMcpServerRequest) =>
    post<McpServer>("/api/settings/mcp-servers", server),
  /** Changes an MCP server and restarts it. */
  updateMcpServer: (id: string, server: SaveMcpServerRequest) =>
    post<McpServer>(`/api/settings/mcp-servers/${encodeURIComponent(id)}`, server, "PUT"),
  /** Removes an MCP server, stopping it and forgetting its sign-in. */
  removeMcpServer: (id: string) =>
    request<void>(`/api/settings/mcp-servers/${encodeURIComponent(id)}`, { method: "DELETE" }),
  /** The plugins folder and the plugins found in it, loaded or not. */
  plugins: () => request<PluginList>("/api/settings/plugins"),
  /** Restarts every MCP server and reloads every plugin, resolving once all
   * have started or failed. */
  reloadExtensions: () => post<ReloadedExtensions>("/api/settings/extensions/reload", {}),
};
