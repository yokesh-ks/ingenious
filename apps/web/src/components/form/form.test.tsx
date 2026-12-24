import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { z } from "zod";
import { useAppForm } from "./form";
import { rules } from "./rules";

function ProviderForm({
  onSave,
}: {
  onSave: (v: { name: string; key: string; tokens: number }) => Promise<void>;
}) {
  const schema = z.object({
    name: rules.required(),
    key: rules.required(),
    tokens: rules.number(1, 100),
  });
  const form = useAppForm({
    defaultValues: { name: "", key: "", tokens: 10 },
    validators: { onChange: schema, onSubmit: schema },
    onSubmit: ({ value }) => onSave(value),
  });
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        void form.handleSubmit();
      }}
    >
      <form.AppField name="name">{(f) => <f.TextField label="Name" />}</form.AppField>
      <form.AppField name="key">{(f) => <f.SecretField label="API key" />}</form.AppField>
      <form.AppField name="tokens">{(f) => <f.NumberField label="Tokens" />}</form.AppField>
      <form.AppForm>
        <form.SubmitButton />
      </form.AppForm>
    </form>
  );
}

describe("form kit", () => {
  it("shows catalogue messages for invalid fields", async () => {
    render(<ProviderForm onSave={async () => {}} />);
    await userEvent.type(screen.getByLabelText("Tokens"), "0");
    await userEvent.clear(screen.getByLabelText("Tokens"));
    await userEvent.type(screen.getByLabelText("Tokens"), "500");
    await userEvent.tab();
    expect(await screen.findByText("Enter 100 or less.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
  });

  it("hides secrets until asked", async () => {
    render(<ProviderForm onSave={async () => {}} />);
    const key = screen.getByLabelText("API key");
    expect(key).toHaveAttribute("type", "password");
    await userEvent.click(screen.getByRole("button", { name: "Show the value" }));
    expect(key).toHaveAttribute("type", "text");
  });

  it("submits valid values", async () => {
    const saved = vi.fn<(v: { name: string; key: string; tokens: number }) => Promise<void>>(
      async () => {},
    );
    render(<ProviderForm onSave={saved} />);
    await userEvent.type(screen.getByLabelText("Name"), "OpenRouter");
    await userEvent.type(screen.getByLabelText("API key"), "sk-1");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(saved).toHaveBeenCalledWith({ name: "OpenRouter", key: "sk-1", tokens: 10 }),
    );
  });
});
