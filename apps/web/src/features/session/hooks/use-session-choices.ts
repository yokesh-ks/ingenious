import { useState } from "react";
import { api } from "@/api/client";
import type { ApprovalMode, SessionModel } from "@/api/types";

/**
 * Changes the open session's approval mode and model, reloading its list after
 * each change and reporting a failure through `onError` (`null` clears it).
 */
export function useSessionChoices(
  sessionId: string | null,
  reload: () => void,
  onError: (message: string | null) => void,
) {
  const [savingMode, setSavingMode] = useState(false);
  const [savingModel, setSavingModel] = useState(false);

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
    changeApprovalMode: (mode: ApprovalMode) =>
      save(setSavingMode, (id) => api.setApprovalMode(id, mode)),
    changeModel: (model: SessionModel) =>
      save(setSavingModel, (id) => api.setSessionModel(id, model)),
  };
}
