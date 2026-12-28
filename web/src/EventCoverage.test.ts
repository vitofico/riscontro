import { expect, test } from "vitest";
import { coverageIndex, groupStories } from "./EventCoverage";
import { empty } from "./profile";
import type { Story } from "./data";
const date="2026-03-01";
function report(id:string,step:string,hour:string,rank=1):Story {
  return {id,version:1,title:id,date,country:"WORLD",topic:"World",summary:"",claims:[],timeline:[],
    episode:{key:"incident",step,rank}, sources:[{id,lang:"en",title:id,url:"",social:false,date,
      text:"",origin:id,outlet:id,published_at:date+"T"+hour+":00:00Z"}]};
}
const first=report("a","strike","09",2), repeat=report("b","strike","11",2);
const profile={...empty,read:{a:{at:Date.parse(date+"T10:00:00Z"),date,version:1,ids:["a"]}}};
test("a repeat never marks its source read and stays out of Unread",()=>{
  const rows=[repeat,first];
  const index=coverageIndex(rows,profile);
  expect(index.get("incident")).toMatchObject({caughtUp:true,articles:2,outlets:2});
  expect(groupStories(rows,index,profile,true)).toEqual([]);
  expect(Object.keys(profile.read)).toEqual(["a"]);
});
test("surface a material follow-up once and retain the whole record",()=>{
  const next=report("c","reaction","12");
  const rows=[repeat,first,next,report("d","extra","13",0)];
  const index=coverageIndex(rows,profile);
  expect(groupStories(rows,index,profile,true)).toEqual([next]);
  expect(index.get("incident")?.developments).toHaveLength(2);
  expect(index.get("incident")?.members).toHaveLength(4);
  expect(coverageIndex([first],profile).size).toBe(0);
});
test("corrections to a read report survive the episode",()=>{
  const corrected={...first,version:2};
  expect(coverageIndex([repeat,corrected],profile).get("incident")?.updates).toEqual([corrected]);
});