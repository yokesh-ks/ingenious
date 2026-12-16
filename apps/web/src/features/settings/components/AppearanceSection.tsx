import { type LucideIcon, MonitorIcon, MoonIcon, SunIcon } from "lucide-react";
import { selectClass } from "@/features/sandbox/components/ModelFields";
import { type ThemePreference, useTheme } from "@/hooks/use-theme";
import { LOCALES, t } from "@/i18n";
import { useLocale } from "@/i18n/use-locale";

const OPTIONS: { value: ThemePreference; label: string; icon: LucideIcon }[] = [
  {
    value: "light",
    get label() {
      return t("settings.theme.light");
    },
    icon: SunIcon,
  },
  {
    value: "dark",
    get label() {
      return t("settings.theme.dark");
    },
    icon: MoonIcon,
  },
  {
    value: "system",
    get label() {
      return t("settings.theme.system");
    },
    icon: MonitorIcon,
  },
];

/** Picks the UI's language among those translated end to end. */
function LanguagePicker() {
  const { locale, setLocale } = useLocale();
  return (
    <label className="flex max-w-xs flex-col gap-1 text-sm">
      {t("settings.appearanceSection.language")}
      <select className={selectClass} value={locale} onChange={(e) => setLocale(e.target.value)}>
        {LOCALES.map((option) => (
          <option key={option.id} value={option.id} lang={option.id}>
            {option.name}
          </option>
        ))}
      </select>
    </label>
  );
}

/** Picks the theme (a fixed one, or whatever the system uses) and the
 * language. */
export default function AppearanceSection() {
  const { preference, setPreference } = useTheme();

  return (
    <div className="flex flex-col gap-6">
      <ThemePicker preference={preference} setPreference={setPreference} />
      <LanguagePicker />
    </div>
  );
}

function ThemePicker({
  preference,
  setPreference,
}: {
  preference: ThemePreference;
  setPreference: (preference: ThemePreference) => void;
}) {
  return (
    <fieldset className="grid grid-cols-3 gap-3">
      <legend className="sr-only">{t("settings.appearanceSection.theme")}</legend>
      {OPTIONS.map(({ value, label, icon: Icon }) => (
        <label
          key={value}
          className="flex cursor-pointer flex-col items-center gap-2 rounded-xl border px-2 py-5 text-sm transition-colors hover:bg-muted/50 has-checked:border-foreground/30 has-checked:bg-muted has-focus-visible:ring-2 has-focus-visible:ring-ring"
        >
          <input
            type="radio"
            name="theme"
            className="sr-only"
            value={value}
            checked={preference === value}
            onChange={() => setPreference(value)}
          />
          <Icon className="size-5" aria-hidden="true" />
          {label}
        </label>
      ))}
    </fieldset>
  );
}
