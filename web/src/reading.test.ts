import { expect, test } from "vitest";
import { favorite, styleKey } from "./reading";

test("recent choices break ties for style and duration independently", () => {
  const technical = {style:"technical", depth:"long"} as const;
  const plain = {style:"plain", depth:"short"} as const;
  expect(favorite([])).toBeUndefined();
  expect(favorite([technical,plain])).toEqual(plain);
  expect(favorite([technical,plain,{...technical,depth:"short"}]))
    .toEqual({style:"technical",depth:"short"});
  expect(styleKey("one")).not.toEqual(styleKey("two"));
});

import { vi } from "vitest";
import { pollPreview } from "./reading";
test("a late preview cannot replace the final answer or cross story revisions", async () => {
  vi.useFakeTimers();
  try {
    const show = vi.fn();
    const reply = {retrying:true, article:{coverage:"single",version:2,claims:[{}]}};
    let active = true;
    const stale = pollPreview(async <T>()=>reply as T,"id",1,()=>active,show);
    await vi.advanceTimersByTimeAsync(1500);
    await stale;
    expect(show).toHaveBeenCalledWith(undefined);
    show.mockClear();
    const late = pollPreview(async <T>()=>{active=false; return reply as T},"id",2,()=>active,show);
    await vi.advanceTimersByTimeAsync(1500);
    await late;
    expect(show).not.toHaveBeenCalled();
  } finally { vi.useRealTimers(); }
});
