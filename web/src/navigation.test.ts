import { afterEach, expect, it, vi } from "vitest";
import { focusRegion } from "./navigation";

afterEach(() => vi.unstubAllGlobals());

it("returns focus after removal without stealing a new watch phrase", () => {
  const title = { focus: vi.fn(), getBoundingClientRect: () => ({ top: 10, bottom: 60 }) };
  const page = { body: {}, activeElement: {}, getElementById: () => title };
  let frame: FrameRequestCallback;
  vi.stubGlobal("document", page);
  vi.stubGlobal("requestAnimationFrame", (next: FrameRequestCallback) => { frame = next; });
  vi.stubGlobal("getComputedStyle", () => ({ scrollMarginTop: "0" }));
  vi.stubGlobal("innerHeight", 800);

  focusRegion("collection-title");
  page.activeElement = { tagName: "INPUT" };
  frame!(0);
  expect(title.focus).not.toHaveBeenCalled();

  focusRegion("collection-title");
  page.activeElement = page.body;
  frame!(1);
  expect(title.focus).toHaveBeenCalledOnce();
});
