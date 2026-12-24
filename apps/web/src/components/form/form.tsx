import { createFormHook, createFormHookContexts, useStore } from "@tanstack/react-form";
import { Eye, EyeOff } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Field, FieldDescription, FieldError, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Spinner } from "@/components/ui/spinner";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { t } from "@/i18n";

export const { fieldContext, formContext, useFieldContext, useFormContext } =
  createFormHookContexts();

type Common = { label: ReactNode; description?: ReactNode };
export type Choice = { value: string; label: ReactNode };

/** The field's errors as messages, shown once the field was touched or submitted. */
function useErrors() {
  const field = useFieldContext<unknown>();
  const errors = useStore(field.store, (s) => s.meta.errors);
  const shown = useStore(
    field.store,
    (s) => s.meta.isTouched || field.form.state.submissionAttempts > 0,
  );
  if (!shown) return [];
  return errors.map((e) => ({
    message: typeof e === "string" ? e : (e as { message?: string })?.message,
  }));
}

function Shell({ label, description, id, children }: Common & { id: string; children: ReactNode }) {
  const errors = useErrors();
  return (
    <Field data-invalid={errors.length > 0 || undefined}>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      {children}
      {description && <FieldDescription>{description}</FieldDescription>}
      <FieldError errors={errors} />
    </Field>
  );
}

function TextField({
  label,
  description,
  placeholder,
  type = "text",
}: Common & { placeholder?: string; type?: string }) {
  const field = useFieldContext<string>();
  const id = useId();
  const invalid = useErrors().length > 0;
  return (
    <Shell id={id} label={label} description={description}>
      <Input
        id={id}
        name={field.name}
        type={type}
        value={field.state.value ?? ""}
        placeholder={placeholder}
        aria-invalid={invalid || undefined}
        onBlur={field.handleBlur}
        onChange={(e) => field.handleChange(e.target.value)}
      />
    </Shell>
  );
}

function NumberField({ label, description, min, max }: Common & { min?: number; max?: number }) {
  const field = useFieldContext<number>();
  const id = useId();
  return (
    <Shell id={id} label={label} description={description}>
      <Input
        id={id}
        name={field.name}
        type="number"
        inputMode="decimal"
        min={min}
        max={max}
        value={Number.isFinite(field.state.value) ? field.state.value : ""}
        onBlur={field.handleBlur}
        onChange={(e) => field.handleChange(e.target.valueAsNumber)}
      />
    </Shell>
  );
}

/** A secret, such as an API key: hidden by default, never shown back by the host. */
function SecretField({ label, description, placeholder }: Common & { placeholder?: string }) {
  const field = useFieldContext<string>();
  const id = useId();
  const [visible, setVisible] = useState(false);
  return (
    <Shell id={id} label={label} description={description}>
      <div className="relative">
        <Input
          id={id}
          name={field.name}
          type={visible ? "text" : "password"}
          autoComplete="off"
          spellCheck={false}
          value={field.state.value ?? ""}
          placeholder={placeholder}
          className="pr-9 font-mono"
          onBlur={field.handleBlur}
          onChange={(e) => field.handleChange(e.target.value)}
        />
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className="absolute top-1/2 right-0.5 size-7 -translate-y-1/2"
          aria-label={visible ? t("web.form.hideSecret") : t("web.form.showSecret")}
          onClick={() => setVisible(!visible)}
        >
          {visible ? <EyeOff /> : <Eye />}
        </Button>
      </div>
    </Shell>
  );
}

function TextareaField({
  label,
  description,
  placeholder,
  rows = 4,
}: Common & { placeholder?: string; rows?: number }) {
  const field = useFieldContext<string>();
  const id = useId();
  return (
    <Shell id={id} label={label} description={description}>
      <Textarea
        id={id}
        name={field.name}
        rows={rows}
        value={field.state.value ?? ""}
        placeholder={placeholder}
        onBlur={field.handleBlur}
        onChange={(e) => field.handleChange(e.target.value)}
      />
    </Shell>
  );
}

function SelectField({ label, description, choices }: Common & { choices: Choice[] }) {
  const field = useFieldContext<string>();
  const id = useId();
  return (
    <Shell id={id} label={label} description={description}>
      <Select value={field.state.value} onValueChange={(v) => field.handleChange(v)}>
        <SelectTrigger id={id} onBlur={field.handleBlur}>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {choices.map((c) => (
            <SelectItem key={c.value} value={c.value}>
              {c.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Shell>
  );
}

function SwitchField({ label, description }: Common) {
  const field = useFieldContext<boolean>();
  const id = useId();
  return (
    <Field orientation="horizontal">
      <Switch
        id={id}
        checked={field.state.value}
        onCheckedChange={(on) => field.handleChange(on)}
      />
      <div className="grid gap-0.5">
        <FieldLabel htmlFor={id}>{label}</FieldLabel>
        {description && <FieldDescription>{description}</FieldDescription>}
      </div>
    </Field>
  );
}

function CheckboxField({ label, description }: Common) {
  const field = useFieldContext<boolean>();
  const id = useId();
  return (
    <Field orientation="horizontal">
      <Checkbox
        id={id}
        checked={field.state.value}
        onCheckedChange={(on) => field.handleChange(on === true)}
      />
      <div className="grid gap-0.5">
        <FieldLabel htmlFor={id}>{label}</FieldLabel>
        {description && <FieldDescription>{description}</FieldDescription>}
      </div>
    </Field>
  );
}

function RadioField({ label, description, choices }: Common & { choices: Choice[] }) {
  const field = useFieldContext<string>();
  const id = useId();
  return (
    <fieldset className="grid gap-2">
      <legend className="text-sm font-medium">{label}</legend>
      <RadioGroup value={field.state.value} onValueChange={(v) => field.handleChange(v)}>
        {choices.map((c) => (
          <Field key={c.value} orientation="horizontal">
            <RadioGroupItem value={c.value} id={`${id}-${c.value}`} />
            <FieldLabel htmlFor={`${id}-${c.value}`}>{c.label}</FieldLabel>
          </Field>
        ))}
      </RadioGroup>
      {description && <FieldDescription>{description}</FieldDescription>}
    </fieldset>
  );
}

/** Saves the form; disabled until something changed and while saving. */
function SubmitButton({ children }: { children?: ReactNode }) {
  const form = useFormContext();
  const [canSubmit, submitting, dirty] = useStore(form.store, (s) => [
    s.canSubmit,
    s.isSubmitting,
    s.isDirty,
  ]);
  return (
    <Button type="submit" disabled={!canSubmit || submitting || !dirty}>
      {submitting && <Spinner />}
      {children ?? t("web.form.save")}
    </Button>
  );
}

/** The form kit: `useAppForm` with Ingenious's field components (#745). */
export const { useAppForm, withForm } = createFormHook({
  fieldContext,
  formContext,
  fieldComponents: {
    TextField,
    NumberField,
    SecretField,
    TextareaField,
    SelectField,
    SwitchField,
    CheckboxField,
    RadioField,
  },
  formComponents: { SubmitButton },
});
