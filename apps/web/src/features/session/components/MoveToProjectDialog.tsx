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
            <DialogTitle>Move chat to a project</DialogTitle>
            <DialogDescription>
              The chat's folder moves into a new folder, which becomes a git repository and opens as
              a project. The chat and its history become the project's session.
            </DialogDescription>
          </DialogHeader>
          <div className="flex flex-col gap-2">
            <Label htmlFor="move-parent">Parent folder</Label>
            <div className="flex gap-2">
              <Input
                id="move-parent"
                value={parent}
                placeholder="/path/to/folder"
                onChange={(event) => setParent(event.target.value)}
              />
              <Button type="button" variant="outline" disabled={picking} onClick={browse}>
                Choose…
              </Button>
            </div>
          </div>
          <div className="flex flex-col gap-2">
            <Label htmlFor="move-name">Project name</Label>
            <Input id="move-name" value={name} onChange={(event) => setName(event.target.value)} />
          </div>
          {error && (
            <p role="alert" className="text-sm text-destructive">
              {error}
            </p>
          )}
          <DialogFooter>
            <Button type="button" variant="outline" disabled={moving} onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" disabled={moving || parent.trim() === "" || name.trim() === ""}>
              Move to project
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
