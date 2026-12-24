import { Pencil, Trash2 } from "lucide-react";
import { useState } from "react";
import { DataTable, dataColumns } from "@/components/data-table";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { t, tn } from "@/i18n";
import type { Customer } from "@/protocol";
import { useCustomers } from "./api-more";

const blank = { name: "", email: "", company: "", notes: "" };

function CustomerForm({ editing, onDone }: { editing: Customer | null; onDone: () => void }) {
  const customers = useCustomers();
  const [form, setForm] = useState(editing ? { ...editing } : blank);
  const field = (key: keyof typeof blank, label: string) => (
    <div className="flex flex-col gap-1.5">
      <Label htmlFor={`customer-${key}`} className="text-xs text-ink-muted">
        {label}
      </Label>
      {key === "notes" ? (
        <Textarea
          id={`customer-${key}`}
          rows={2}
          value={form[key]}
          onChange={(e) => setForm({ ...form, [key]: e.target.value })}
        />
      ) : (
        <Input
          id={`customer-${key}`}
          type={key === "email" ? "email" : "text"}
          value={form[key]}
          onChange={(e) => setForm({ ...form, [key]: e.target.value })}
        />
      )}
    </div>
  );
  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    if (!form.name.trim()) return;
    const body = {
      name: form.name.trim(),
      email: form.email,
      company: form.company,
      notes: form.notes,
    };
    const done = {
      onSuccess: () => {
        setForm(blank);
        onDone();
      },
    };
    if (editing) customers.save.mutate({ id: editing.id, body }, done);
    else customers.create.mutate(body, done);
  };
  return (
    <form
      onSubmit={submit}
      aria-label={
        editing ? t("work.customers.edit", { name: editing.name }) : t("work.customers.new")
      }
      className="grid max-w-2xl gap-3 rounded-lg border border-line p-4 sm:grid-cols-3"
    >
      {field("name", t("work.customers.name"))}
      {field("email", t("work.customers.email"))}
      {field("company", t("work.customers.company"))}
      <div className="sm:col-span-3">{field("notes", t("work.customers.notes"))}</div>
      <div className="flex gap-2 sm:col-span-3">
        <Button type="submit" size="sm" disabled={!form.name.trim()}>
          {t("work.customers.save")}
        </Button>
        {editing && (
          <Button type="button" size="sm" variant="ghost" onClick={onDone}>
            {t("work.customers.cancel")}
          </Button>
        )}
      </div>
    </form>
  );
}

const columns = dataColumns<Customer>();

/** The people work is for, each linkable to work items. */
export function CustomersPage() {
  const customers = useCustomers();
  const [editing, setEditing] = useState<Customer | null>(null);
  const columnList = [
    columns.accessor("name", { header: t("work.customers.name") }),
    columns.accessor("email", { header: t("work.customers.email") }),
    columns.accessor("company", { header: t("work.customers.company") }),
    columns.accessor("item_count", {
      header: t("work.page.title"),
      cell: (c) => tn("work.customers.items", c.getValue()),
    }),
    columns.display({
      id: "actions",
      cell: (c) => (
        <div className="flex justify-end gap-1">
          <Button
            size="icon-xs"
            variant="ghost"
            aria-label={t("work.customers.edit", { name: c.row.original.name })}
            onClick={() => setEditing(c.row.original)}
          >
            <Pencil />
          </Button>
          <Button
            size="icon-xs"
            variant="ghost"
            aria-label={t("work.customers.delete", { name: c.row.original.name })}
            onClick={() => customers.remove.mutate(c.row.original.id)}
          >
            <Trash2 />
          </Button>
        </div>
      ),
    }),
  ];
  return (
    <div className="flex flex-col gap-4 p-4">
      <p className="max-w-2xl text-sm text-ink-muted">{t("work.customers.intro")}</p>
      <CustomerForm key={editing?.id ?? "new"} editing={editing} onDone={() => setEditing(null)} />
      <DataTable
        data={customers.list.data ?? []}
        columns={columnList}
        getRowId={(c) => c.id}
        label={t("work.customers.title")}
        loading={customers.list.isPending}
        empty={t("work.customers.none")}
        searchPlaceholder={t("web.work.searchCustomers")}
      />
    </div>
  );
}
