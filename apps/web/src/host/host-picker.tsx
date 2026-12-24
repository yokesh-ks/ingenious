import { type FormEvent, useState } from "react";
import { t } from "@/i18n";
import { normaliseHost } from "./client";
import { useHostSwitch } from "./context";

/**
 * Moves the app to another host, or back to the one that served it. Each
 * host keeps its own pairing, so moving back needs no new pairing.
 */
export function HostPicker() {
  const { base, switchTo } = useHostSwitch();
  const [address, setAddress] = useState("");
  const [invalid, setInvalid] = useState(false);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    const next = normaliseHost(address);
    if (next === null || next === "") {
      setInvalid(true);
      return;
    }
    setInvalid(false);
    switchTo(next);
  };
  return (
    <div className="flex w-full flex-col gap-2">
      <p className="text-sm text-ink-muted">
        {base ? t("web.host.picker.remote", { host: base }) : t("web.host.picker.local")}
      </p>
      <form className="flex flex-wrap items-center gap-2" onSubmit={submit} noValidate>
        <input
          value={address}
          onChange={(e) => setAddress(e.target.value)}
          placeholder="192.168.1.20:3000"
          aria-label={t("web.host.picker.address")}
          aria-invalid={invalid || undefined}
          aria-describedby={invalid ? "host-picker-error" : undefined}
          className="h-9 w-60 rounded-md border border-line bg-surface px-3 font-mono text-sm"
        />
        <button
          type="submit"
          className="h-9 rounded-md border border-line px-3 text-sm hover:bg-surface-raised"
        >
          {t("web.host.picker.use")}
        </button>
        {base && (
          <button
            type="button"
            onClick={() => switchTo("")}
            className="h-9 rounded-md px-3 text-sm text-ink-muted hover:text-ink"
          >
            {t("web.host.picker.back")}
          </button>
        )}
      </form>
      {invalid && (
        <p id="host-picker-error" role="alert" className="text-sm text-fault">
          {t("web.host.picker.invalid")}
        </p>
      )}
    </div>
  );
}
