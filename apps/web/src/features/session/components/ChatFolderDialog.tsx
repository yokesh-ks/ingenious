import { type FormEvent, useEffect, useState } from "react";
import { api } from "@/api/client";
import type { ChatFolder } from "@/api/types";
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
import { Textarea } from "@/components/ui/textarea";
import { notifyChatFoldersChanged } from "@/features/session/hooks/use-chat-folders";

interface ChatFolderDialogProps {
  open: boolean;
  /** The folder to edit; `null` creates a new one. */
  folder: ChatFolder | null;
  onSaved?: (folder: ChatFolder) => void;
  onClose: () => void;
}

/**
 * Creates or edits a chat folder: its name and the instruction every chat
 * started in it begins with (PRD §6.2 Chats).
 */
export default function ChatFolderDialog({
  open,
  folder,
  onSaved,
  onClose,
}: ChatFolderDialogProps) {
  const [name, setName] = useState("");
  const [instruction, setInstruction] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open) return;
    setName(folder?.name ?? "");
    setInstruction(folder?.instruction ?? "");
    setError(null);
  }, [open, folder]);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setSaving(true);
    setError(null);
    try {
      const saved = folder
        ? await api.updateChatFolder(folder.id, { name, instruction })
        : await api.createChatFolder({ name, instruction });
      notifyChatFoldersChanged();
      onSaved?.(saved);
      onClose();
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent>
        <form onSubmit={submit} className="flex flex-col gap-4">
          <DialogHeader>
            <DialogTitle>{folder ? "Edit folder" : "New folder"}</DialogTitle>
            <DialogDescription>
              Every chat started in this folder begins with its instruction. Changing the
              instruction affects only chats started afterwards.
            </DialogDescription>
          </DialogHeader>
          <div className="flex flex-col gap-2">
            <Label htmlFor="chat-folder-name">Name</Label>
            <Input
              id="chat-folder-name"
              value={name}
              autoFocus
              onChange={(event) => setName(event.target.value)}
            />
          </div>
          <div className="flex flex-col gap-2">
            <Label htmlFor="chat-folder-instruction">Instruction</Label>
            <Textarea
              id="chat-folder-instruction"
              value={instruction}
              rows={6}
              className="max-h-64"
              placeholder="For example: answer in French, and cite every source."
              onChange={(event) => setInstruction(event.target.value)}
            />
          </div>
          {error && (
            <p role="alert" className="text-sm text-destructive">
              {error}
            </p>
          )}
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" disabled={saving || name.trim() === ""}>
              {folder ? "Save" : "Create folder"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
