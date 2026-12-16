import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { tRich } from "../rich";

describe("tRich", () => {
  it("renders each marked part with its element and keeps the rest as text", () => {
    const { container } = render(
      <p>
        {tRich(
          "settings.providerKeyPanel.getYourKey",
          {
            link: (chunk) => <a href="https://example.test">{chunk}</a>,
          },
          { provider: "Acme" },
        )}
      </p>,
    );
    expect(container).toHaveTextContent("You can get your Acme API key by signing up here.");
    expect(container.querySelector("a")).toHaveTextContent("signing up here");
  });

  it("shows a part as plain text when no element is given for it", () => {
    const { container } = render(<p>{tRich("settings.gitHubSection.pasteAToken", {})}</p>);
    expect(container.querySelector("code")).toBeNull();
    expect(container).toHaveTextContent("with the repo scope");
  });
});
