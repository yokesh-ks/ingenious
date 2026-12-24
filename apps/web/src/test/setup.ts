import "@testing-library/jest-dom/vitest";

// jsdom has no scrolling; the router restores scroll positions.
window.scrollTo = () => {};

// jsdom has no layout; Radix sliders and popovers observe sizes.
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

// jsdom does not scroll; command lists scroll the active option into view.
Element.prototype.scrollIntoView ??= () => {};

// jsdom has no pointer capture; Radix Select asks for it when it opens.
Element.prototype.hasPointerCapture ??= () => false;
Element.prototype.releasePointerCapture ??= () => {};
