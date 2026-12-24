import { render, screen } from "@testing-library/react";
import { demos } from "./demos";

describe("component gallery", () => {
  it.each(Object.entries(demos))("%s renders in light and dark", (_id, demo) => {
    render(
      <>
        {(["light", "dark"] as const).map((theme) => (
          <section key={theme} data-theme={theme} aria-label={theme}>
            {demo.render()}
          </section>
        ))}
      </>,
    );
    expect(screen.getByRole("region", { name: "light" })).not.toBeEmptyDOMElement();
    expect(screen.getByRole("region", { name: "dark" })).not.toBeEmptyDOMElement();
  });
});
