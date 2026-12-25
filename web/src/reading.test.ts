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
