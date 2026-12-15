import { renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useApprovalNotification } from "../../hooks/use-approval-notification";
import type { SessionItem } from "../../session-reducer";

const mockNotification = vi.fn();

function setup(visibilityState: "visible" | "hidden" = "hidden") {
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    get: () => visibilityState,
  });
  Object.defineProperty(window, "Notification", {
    configurable: true,
    value: Object.assign(mockNotification, {
      permission: "granted" as NotificationPermission,
      requestPermission: vi.fn().mockResolvedValue("granted"),
    }),
  });
}

function toolItem(
  callId: string,
  approvalStatus: "pending" | "approve" | "deny" = "pending",
): SessionItem {
  return {
    id: `m-${callId}`,
    role: "tool",
    callId,
    name: "run_command",
    args: {},
    status: "running",
    output: null,
    lines: [],
    hiddenLines: 0,
    exitCode: null,
    meta: null,
    question: null,
    todos: null,
    approval: { kind: "command", command: "ls", path: null, diff: null, status: approvalStatus },
  };
}

afterEach(() => {
  vi.restoreAllMocks();
  mockNotification.mockReset();
  localStorage.clear();
});

describe("useApprovalNotification", () => {
  describe("when tab is in the background", () => {
    beforeEach(() => setup("hidden"));

    it("fires a notification for a pending approval", () => {
      renderHook(() => useApprovalNotification([toolItem("call1")], "My Project"));
      expect(mockNotification).toHaveBeenCalledOnce();
      expect(mockNotification).toHaveBeenCalledWith("My Project", {
        body: "Approval needed",
        tag: "approval",
      });
    });

    it("does not fire when no approval is pending", () => {
      renderHook(() => useApprovalNotification([toolItem("call1", "approve")], "My Project"));
      expect(mockNotification).not.toHaveBeenCalled();
    });

    it("fires only once for the same approval across re-renders", () => {
      const messages = [toolItem("call1")];
      const { rerender } = renderHook(
        ({ msgs, name }: { msgs: SessionItem[]; name: string }) =>
          useApprovalNotification(msgs, name),
        { initialProps: { msgs: messages, name: "My Project" } },
      );
      rerender({ msgs: messages, name: "My Project" });
      expect(mockNotification).toHaveBeenCalledOnce();
    });

    it("fires for each distinct approval", () => {
      const messages: SessionItem[] = [toolItem("call1")];
      const { rerender } = renderHook(
        ({ msgs }: { msgs: SessionItem[] }) => useApprovalNotification(msgs, "My Project"),
        { initialProps: { msgs: messages } },
      );
      rerender({ msgs: [...messages, toolItem("call2")] });
      expect(mockNotification).toHaveBeenCalledTimes(2);
    });

    it("does not fire when projectName is missing", () => {
      renderHook(() => useApprovalNotification([toolItem("call1")], undefined));
      expect(mockNotification).not.toHaveBeenCalled();
    });

    it("requests permission when status is default and notifies if granted", async () => {
      (window.Notification as unknown as { permission: string }).permission = "default";
      const { result: _ } = renderHook(() =>
        useApprovalNotification([toolItem("call1")], "My Project"),
      );
      await vi.waitFor(() => expect(mockNotification).toHaveBeenCalledOnce());
      expect(Notification.requestPermission).toHaveBeenCalled();
    });

    it("does not notify when permission is denied", () => {
      (window.Notification as unknown as { permission: string }).permission = "denied";
      renderHook(() => useApprovalNotification([toolItem("call1")], "My Project"));
      expect(mockNotification).not.toHaveBeenCalled();
    });
  });

  describe("when notifications are disabled in settings", () => {
    beforeEach(() => {
      setup("hidden");
      localStorage.setItem("ingenious-notifications-enabled", "false");
    });

    it("does not fire even when tab is in the background and approval is pending", () => {
      renderHook(() => useApprovalNotification([toolItem("call1")], "My Project"));
      expect(mockNotification).not.toHaveBeenCalled();
    });
  });

  describe("when tab is in the foreground", () => {
    beforeEach(() => setup("visible"));

    it("does not fire a notification", () => {
      renderHook(() => useApprovalNotification([toolItem("call1")], "My Project"));
      expect(mockNotification).not.toHaveBeenCalled();
    });

    it("fires when the tab hides after an approval arrived while visible", () => {
      const { unmount } = renderHook(() =>
        useApprovalNotification([toolItem("call1")], "My Project"),
      );
      expect(mockNotification).not.toHaveBeenCalled();

      Object.defineProperty(document, "visibilityState", {
        configurable: true,
        get: () => "hidden",
      });
      document.dispatchEvent(new Event("visibilitychange"));

      expect(mockNotification).toHaveBeenCalledOnce();
      expect(mockNotification).toHaveBeenCalledWith("My Project", {
        body: "Approval needed",
        tag: "approval",
      });
      unmount();
    });
  });
});
