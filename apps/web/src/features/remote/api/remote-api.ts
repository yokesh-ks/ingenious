import { post, request } from "@/api/client";
import type { ProjectRemote, RemoteCheck, RemoteSession, Session } from "@/api/types";

const project = (id: string) => `/api/projects/${encodeURIComponent(id)}/remote`;

/** Running a project on another machine (PRD §6.2 Remote execution). */
export const remoteApi = {
  /** The machine the project's new sessions run on; `null` for this one. */
  projectRemote: (projectId: string) => request<ProjectRemote | null>(project(projectId)),
  /** Points the project at another machine; its new sessions run there. */
  setProjectRemote: (projectId: string, remote: ProjectRemote) =>
    post<ProjectRemote>(project(projectId), remote, "PUT"),
  /** Makes the project's new sessions run on this machine again. */
  clearProjectRemote: (projectId: string) =>
    request<void>(project(projectId), { method: "DELETE" }),
  /** Whether the project's other machine and its server answer now. */
  checkProjectRemote: (projectId: string) => post<RemoteCheck>(`${project(projectId)}/check`, {}),
  /** Where a session runs when it runs on another machine; `null` here. */
  sessionRemote: (sessionId: string) =>
    request<RemoteSession | null>(`/api/sessions/${encodeURIComponent(sessionId)}/remote`),
  /** Carries a session that ran on another machine on here, with the same
   * history; its next message runs on this machine. */
  resumeHere: (sessionId: string) =>
    post<Session>(`/api/sessions/${encodeURIComponent(sessionId)}/resume-here`, {}),
};
