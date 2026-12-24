import "@testing-library/jest-dom/vitest";

// jsdom has no scrolling; the router restores scroll positions.
window.scrollTo = () => {};
