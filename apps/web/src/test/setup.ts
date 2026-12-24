import "@testing-library/jest-dom/vitest";

// jsdom has no scrolling; the router restores scroll positions.
window.scrollTo = () => {};

// jsdom has no layout; Radix sliders and popovers observe sizes.
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;
