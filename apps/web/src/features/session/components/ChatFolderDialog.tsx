import { FileIcon, PaperclipIcon, XIcon } from "lucide-react";
import { type ChangeEvent, type FormEvent, useEffect, useRef, useState } from "react";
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
import { t } from "@/i18n";

interface ChatFolderDialogProps {
  open: boolean;
  /** The folder to edit; `null` creates a new one. */
  folder: ChatFolder | null;
  onSaved?: (folder: ChatFolder) => void;
  onClose: () => void;
}

/**
 * Creates or edits a chat folder: its name, the instruction every chat
 * started in it begins with, and the reference files each new chat gets
 * read-only copies of (PRD §6.2 Chats). Editing a folder adds and removes
 * files at once; a new folder's files are added when it is created.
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
  /** The saved folder's files, kept current as files are added and removed. */
  const [files, setFiles] = useState<string[]>([]);
  /** Files picked for a folder not created yet. */
  const [pending, setPending] = useState<File[]>([]);
  const picker = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!open) return;
    setName(folder?.name ?? "");
    setInstruction(folder?.instruction ?? "");
    setFiles(folder?.files ?? []);
    setPending([]);
    setError(null);
  }, [open, folder]);

  async function addFiles(event: ChangeEvent<HTMLInputElement>) {
    const picked = Array.from(event.target.files ?? []);
    event.target.value = "";
    if (picked.length === 0) return;
    if (!folder) {
      setPending((list) => [
        ...list.filter((f) => !picked.some((p) => p.name === f.name)),
        ...picked,
      ]);
      return;
    }
    setError(null);
    try {
      for (const file of picked) {
        const saved = await api.addChatFolderFile(folder.id, file);
        setFiles(saved.files);
      }
      notifyChatFoldersChanged();
    } catch (err) {
      setError((err as Error).message);
    }
  }

  async function removeFile(fileName: string) {
    if (!folder) {
      setPending((list) => list.filter((f) => f.name !== fileName));
      return;
    }
    setError(null);
    try {
      const saved = await api.removeChatFolderFile(folder.id, fileName);
      setFiles(saved.files);
      notifyChatFoldersChanged();
    } catch (err) {
      setError((err as Error).message);
    }
  }

  const shownFiles = folder ? files : pending.map((f) => f.name);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setSaving(true);
    setError(null);
    try {
      let saved = folder
        ? await api.updateChatFolder(folder.id, { name, instruction })
        : await api.createChatFolder({ name, instruction });
      for (const file of pending) {
        saved = await api.addChatFolderFile(saved.id, file);
      }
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
            <DialogTitle>
              {folder
                ? t("session.chatFolderDialog.editFolder")
                : t("session.chatFolderDialog.newFolder")}
            </DialogTitle>
            <DialogDescription>
              {t("session.chatFolderDialog.everyChatStartedInThis")}
            </DialogDescription>
          </DialogHeader>
          <div className="flex flex-col gap-2">
            <Label htmlFor="chat-folder-name">{t("common.name")}</Label>
            <Input
              id="chat-folder-name"
              value={name}
              autoFocus
              onChange={(event) => setName(event.target.value)}
            />
          </div>
          <div className="flex flex-col gap-2">
            <Label htmlFor="chat-folder-instruction">
              {t("session.chatFolderDialog.instruction")}
            </Label>
            <Textarea
              id="chat-folder-instruction"
              value={instruction}
              rows={6}
              className="max-h-64"
              placeholder={t("session.chatFolderDialog.forExampleAnswerInFrench")}
              onChange={(event) => setInstruction(event.target.value)}
            />
          </div>
          <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between">
              <span className="text-sm font-medium">
                {t("session.chatFolderDialog.referenceFiles")}
              </span>
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => picker.current?.click()}
              >
                <PaperclipIcon /> {t("session.chatFolderDialog.addFiles")}
              </Button>
              <input
                ref={picker}
                type="file"
                multiple
                hidden
                aria-label={t("session.chatFolderDialog.referenceFilesToAdd")}
                onChange={addFiles}
              />
            </div>
            <p className="text-xs text-muted-foreground">
              {t("session.chatFolderDialog.eachNewChatInThe")}
            </p>
            {shownFiles.length > 0 && (
              <ul
                aria-label={t("session.chatFolderDialog.referenceFiles")}
                className="flex flex-col gap-1"
              >
                {shownFiles.map((fileName) => (
                  <li
                    key={fileName}
                    className="flex items-center gap-2 rounded-md border px-2 py-1 text-sm"
                  >
                    <FileIcon className="size-3.5 shrink-0 text-muted-foreground" />
                    <span className="min-w-0 flex-1 truncate">{fileName}</span>
                    <button
                      type="button"
                      aria-label={t("session.chatFolderDialog.remove", { fileName })}
                      title={t("common.remove")}
                      className="rounded-sm p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground"
                      onClick={() => removeFile(fileName)}
                    >
                      <XIcon className="size-3.5" />
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </div>
          {error && (
            <p role="alert" className="text-sm text-destructive">
              {error}
            </p>
          )}
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              {t("common.cancel")}
            </Button>
            <Button type="submit" disabled={saving || name.trim() === ""}>
              {folder ? t("common.save") : t("session.chatFolderDialog.createFolder")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
