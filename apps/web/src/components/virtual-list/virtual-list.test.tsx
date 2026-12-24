import { render, screen } from "@testing-library/react";
import { VirtualList } from "./virtual-list";

const lines = (n: number) => Array.from({ length: n }, (_, i) => `line ${i}`);

describe("VirtualList", () => {
  beforeEach(() => {
    // jsdom has no layout: give the scroller a size.
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(320);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(800);
  });
  afterEach(() => vi.restoreAllMocks());

  it("draws only the rows in view of 10,000 items", () => {
    render(
      <VirtualList
        items={lines(10_000)}
        getKey={(l) => l}
        renderItem={(l) => <span>{l}</span>}
        label="Output"
      />,
    );
    const drawn = screen.getAllByRole("listitem");
    expect(drawn.length).toBeGreaterThan(5);
    expect(drawn.length).toBeLessThan(40);
    expect(screen.getByText("line 0")).toBeInTheDocument();
    expect(screen.queryByText("line 9999")).not.toBeInTheDocument();
  });

  it("scrolls to the end when it sticks to the end", async () => {
    vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockReturnValue(10_000 * 32);
    const scrollTo = vi.fn<(options?: ScrollToOptions) => void>();
    Element.prototype.scrollTo = scrollTo as unknown as Element["scrollTo"];
    render(
      <VirtualList
        items={lines(10_000)}
        getKey={(l) => l}
        renderItem={(l) => <span>{l}</span>}
        stickToEnd
      />,
    );
    await vi.waitFor(() => expect(scrollTo).toHaveBeenCalled());
    const tops = scrollTo.mock.calls.map((c) => (c[0] as ScrollToOptions).top ?? 0);
    const top = Math.max(...tops);
    expect(top).toBeGreaterThan(10_000 * 32 - 400);
  });
});
