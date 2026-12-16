import { type FormEvent, useEffect, useState } from "react";
import { api } from "@/api/client";
import type { Session } from "@/api/types";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { t } from "@/i18n";

interface MoveToProjectDialogProps {
  open: boolean;
  chat: Session;
  /** Called with the session, now in its project, once the move is done. */
  onMoved: (session: Session) => void;
  onClose: () => void;
}

/** A folder name suggested from a chat's title. */
export function suggestedFolderName(title: string): string {
  return title
    .replace(/[\\/:*?"<>|]+/g, "-")
    .replace(/\s+/g, " ")
    .trim()
    .slice(0, 60);
}

/**
 * Asks where a chat's folder goes when it becomes a project: an existing
 * parent folder, chosen with the system's folder dialog or typed, and a new
 * folder name (PRD §6.2 Chats). The server refuses a folder that exists.
 */
export default function MoveToProjectDialog({
  open,
  chat,
  onMoved,
  onClose,
}: MoveToProjectDialogProps) {
  const [parent, setParent] = useState("");
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [picking, setPicking] = useState(false);
  const [moving, setMoving] = useState(false);

  useEffect(() => {
    if (open) {
      setName(suggestedFolderName(chat.title));
      setError(null);
    }
  }, [open, chat.title]);

  async function browse() {
    setError(null);
    setPicking(true);
    try {
      const { path } = await api.pickFolder();
      if (path !== null) setParent(path);
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setPicking(false);
    }
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    setMoving(true);
    setError(null);
    try {
      const moved = await api.moveToProject(chat.id, { parent: parent.trim(), name: name.trim() });
      onMoved(moved);
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setMoving(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={(next) => !next && !moving && onClose()}>
      <DialogContent>
        <form onSubmit={submit} className="flex flex-col gap-4">
          <DialogHeader>
            <DialogTitle>{t("session.moveToProjectDialog.moveChatToAProject")}</DialogTitle>
            <DialogDescription>
              {t("session.moveToProjectDialog.theChatSFolderMoves")}
            </DialogDescription>
          </DialogHeader>
          <div className="flex flex-col gap-2">
            <Label htmlFor="move-parent">{t("session.moveToProjectDialog.parentFolder")}</Label>
            <div className="flex gap-2">
              <Input
                id="move-parent"
                value={parent}
                placeholder={t("session.moveToProjectDialog.pathToFolder")}
                onChange={(event) => setParent(event.target.value)}
              />
              <Button type="button" variant="outline" disabled={picking} onClick={browse}>
                {t("session.moveToProjectDialog.choose")}
              </Button>
            </div>
          </div>
          <div className="flex flex-col gap-2">
            <Label htmlFor="move-name">{t("session.moveToProjectDialog.projectName")}</Label>
            <Input id="move-name" value={name} onChange={(event) => setName(event.target.value)} />
          </div>
          {error && (
            <p role="alert" className="text-sm text-destructive">
              {error}
            </p>
          )}
          <DialogFooter>
            <Button type="button" variant="outline" disabled={moving} onClick={onClose}>
              {t("common.cancel")}
            </Button>
            <Button type="submit" disabled={moving || parent.trim() === "" || name.trim() === ""}>
              {t("session.moveToProjectDialog.moveToProject")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
