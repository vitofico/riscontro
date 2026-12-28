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
test("a well-covered event keeps its headline beside a recent development", () => {
  const main = {...first, sources:[...first.sources, {...first.sources[0],id:"z",outlet:"Second"}]};
  const change = report("new","decision","13");
  const rows = [repeat,change,main];
  const index = coverageIndex(rows,empty);
  expect(index.get("incident")).toMatchObject({lead:main,highlight:change});
  expect(groupStories(rows,index,empty,false)).toEqual([main]);
  expect(groupStories(rows,coverageIndex(rows,profile),profile,false)).toEqual([change]);
  const late = {...profile,read:{a:{...profile.read.a,at:Date.parse(date+"T14:00:00Z")}}};
  expect(coverageIndex(rows,late).get("incident")?.highlight).toBeUndefined();
  expect(coverageIndex([repeat,change],empty).get("incident")?.lead).toBe(repeat);
});
test("a previous day's stronger account does not displace today's report", () => {
  const earlier = {...first,date:"2026-02-28",sources:[...first.sources,{...first.sources[0],outlet:"Second"}]};
  expect(coverageIndex([repeat,earlier],empty).get("incident")?.lead).toBe(repeat);
});

test("use the most recent visit and skip superseded details unless corrected",()=>{
  const latest = {...profile,read:{...profile.read,
    b:{...profile.read.a,ids:["b"],at:Date.parse(date+"T13:00:00Z")}}};
  const news = report("new","decision","14");
  for (const [specific,vague] of [["result","forecast"],["toll-21","toll-"],["death-2","death-"]]) {
    const rows=[first,report("b",specific,"11"),report("c","search","12"),report("d",vague,"15"),news];
    expect(coverageIndex(rows,latest).get("incident")?.updates).toEqual([news]);
    expect(coverageIndex(rows,profile).get("incident")?.updates).toContain(rows[2]);
    const correction={...rows[3],id:"a",version:2};
    expect(coverageIndex([...rows.slice(1,3),correction],latest).get("incident")?.updates).toEqual([correction]);
  }
});
