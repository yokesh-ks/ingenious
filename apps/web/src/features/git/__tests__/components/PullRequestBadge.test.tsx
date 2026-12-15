import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { PullRequestState } from "@/api/types";
import PullRequestBadge from "../../components/PullRequestBadge";

const pr = (state: PullRequestState) => ({
  number: 9,
  url: "https://github.com/acme/widgets/pull/9",
  title: "Add widgets",
  state,
});

describe("PullRequestBadge", () => {
  it("shows the number and state, linking to the pull request", () => {
    render(<PullRequestBadge pullRequest={pr("open")} />);
    const link = screen.getByRole("link", { name: "Pull request #9: Open" });
    expect(link).toHaveAttribute("href", "https://github.com/acme/widgets/pull/9");
    expect(link).toHaveTextContent("#9 Open");
  });

  it.each([
    ["draft", "Draft"],
    ["merged", "Merged"],
    ["closed", "Closed"],
  ] as const)("shows a %s pull request as such", (state, label) => {
    render(<PullRequestBadge pullRequest={pr(state)} />);
    expect(screen.getByRole("link", { name: `Pull request #9: ${label}` })).toHaveTextContent(
      `#9 ${label}`,
    );
  });

  it("shows nothing without a pull request", () => {
    const { container } = render(<PullRequestBadge pullRequest={null} />);
    expect(container).toBeEmptyDOMElement();
  });

  it("says why the state may be out of date", () => {
    render(<PullRequestBadge pullRequest={pr("open")} error="cannot reach GitHub" />);
    expect(screen.getByRole("link")).toHaveAttribute(
      "title",
      "Add widgets. Could not refresh: cannot reach GitHub",
    );
  });
});
