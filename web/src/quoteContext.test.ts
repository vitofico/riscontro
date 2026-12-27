import {it,expect} from "vitest";
import {quoteContext} from "./quoteContext";
it("preserves original offsets after combining marks and emoji",()=>{
  expect(quoteContext("🍐 cafe\u0301, the\u0301 vert.","thé")).toEqual(["🍐 cafe\u0301, ","the\u0301"," vert."]);
  expect(quoteContext("thé, the\u0301","thé")).toBeUndefined();
  expect(quoteContext("ababa","aba")).toBeUndefined();
});
