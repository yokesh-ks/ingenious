import { useState } from "react";
import { api } from "@/api/client";
import type { ApprovalMode, SessionModel } from "@/api/types";

/**
 * Changes the open session's approval mode, model and agent, reloading its list after
 * each change and reporting a failure through `onError` (`null` clears it).
 */
export function useSessionChoices(
  sessionId: string | null,
  reload: () => void,
  onError: (message: string | null) => void,
) {
  const [savingMode, setSavingMode] = useState(false);
  const [savingModel, setSavingModel] = useState(false);
  const [savingAgent, setSavingAgent] = useState(false);

  async function save(
    setSaving: (saving: boolean) => void,
    change: (id: string) => Promise<unknown>,
  ) {
    if (!sessionId) return;
    setSaving(true);
    onError(null);
    try {
      await change(sessionId);
      reload();
    } catch (err) {
      onError((err as Error).message);
    } finally {
      setSaving(false);
    }
  }

  return {
    savingMode,
    savingModel,
    savingAgent,
    changeApprovalMode: (mode: ApprovalMode) =>
      save(setSavingMode, (id) => api.setApprovalMode(id, mode)),
    changeModel: (model: SessionModel) =>
      save(setSavingModel, (id) => api.setSessionModel(id, model)),
    /** Makes the session act as a project agent, or the default one for `null`. */
    changeAgent: (agent: string | null) =>
      save(setSavingAgent, (id) => api.setSessionAgent(id, agent)),
  };
}
