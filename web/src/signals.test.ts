import { test, expect } from "vitest";
import { signal,normalize } from "./signals";
import type { Story,Article,Claim } from "./data";

test("wire duplicates, posts, institutions and unsupported agreements are not independent",()=>{
  const a={id:"a",origin:"Wire",outlet:"Daily"} as Article;
  const b={...a,id:"b",outlet:"Other"};
  const post={...a,id:"p",outlet:"@media",origin:"Social",social:true};
  const direct={...a,id:"d",primary:true,origin:"Gov",outlet:"Ministry"};
  const agreement:Claim={kind:"agreement",sources:["a","b"],text:"One fact"};
  const story={sources:[a,b,post,direct],claims:[agreement]} as Story;
  expect(signal(story)).toBe("single");
  expect(signal({...story,sources:[direct]})).toBe("direct");
  expect(signal({...story,sources:[post]})).toBe("unclear");
  const pair={...story,sources:[a,{...b,origin:"Desk"}]};
  expect(signal({...pair,claims:[]})).toBe("multiple");
  expect(signal(pair)).toBe("agreement");
  expect(signal({...pair,claims:[agreement,{...agreement,kind:"disputed"}]})).toBe("conflict");
  expect(normalize("ECLISSI · España")).toBe("eclissi espana");
});
