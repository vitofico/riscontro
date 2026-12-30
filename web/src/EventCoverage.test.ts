import { graphNodes } from "./EventGraph";
import { todayRows } from "./Today";
import { record } from "./profile";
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
  expect(groupStories(rows,index,empty,false,true)).toEqual([change]);
  expect(groupStories(rows,coverageIndex(rows,profile),profile,false)).toEqual([change]);
  const late = {...profile,read:{a:{...profile.read.a,at:Date.parse(date+"T14:00:00Z")}}};
  expect(coverageIndex(rows,late).get("incident")?.highlight).toBe(change);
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
    expect(coverageIndex(rows,latest).get("incident")?.updates).toEqual([news,rows[2]]);
    expect(coverageIndex(rows,profile).get("incident")?.updates).toContain(rows[2]);
    const correction={...rows[3],id:"a",version:2};
    expect(coverageIndex([...rows.slice(1,3),correction],latest).get("incident")?.updates).toEqual([correction,rows[2]]);
  }
});

test("late repeats and secondary sources cannot reorder developments",()=>{
  const early=report("e","response","11"), latest=report("f","decision","13");
  const repeat=report("g","response","15");
  const padded={...first,sources:[...first.sources,...report("new","strike","16").sources]};
  const rows=[padded,early,latest,repeat];
  const index=coverageIndex(rows,profile);
  const nodes=graphNodes(padded,rows);
  expect(nodes.map(n=>n.lead.id)).toEqual(["a","e","f"]);
  expect(nodes[0].at).toBe(Date.parse(date+"T09:00:00Z"));
  const current=graphNodes(repeat,rows)[1];
  expect(current.lead.id).toBe("g");
  expect(current.at).toBe(Date.parse(date+"T11:00:00Z"));
  expect(index.get("incident")).toMatchObject({lead:padded,highlight:latest,updates:[latest,repeat]});
  expect(index.get("incident")?.members).toEqual([padded,repeat,latest,early]);
  expect(groupStories(rows,index,profile,true)).toEqual([latest]);
  const late={...profile,read:{z:{...profile.read.a,ids:["z"]}}};
  const before=report("z","background","08",0);
  expect(coverageIndex([before,...rows],late).get("incident")?.updates).toEqual([latest,repeat,padded]);
});
test("prefer concise corroborated leads and leave forecasts in full coverage",()=>{
  const votes=[report("a","result","11",2),report("longer","result","12",2)]
    .map(s=>({...s,sources:[...s.sources,{...s.sources[0],id:"extra",outlet:"Second"}]}));
  const rows=[...votes,report("p","projection","13"),report("q","forecast","14")];
  const group=coverageIndex(rows,empty).get("incident")!;
  expect(group.lead).toBe(votes[0]);
  expect(group.developments).toEqual([votes[0]]);
  expect(group.members).toHaveLength(4);
  expect(group.highlight).toBeUndefined();
});

test("one node per development with reports attached to their origin",()=>{
  const next=report("c","reopening","13");
  const wire={...repeat,sources:[{...repeat.sources[0],origin:first.sources[0].origin}]};
  const nodes=graphNodes(first,[next,first,wire]);
  expect(nodes.map(n=>n.lead.id)).toEqual(["a","c"]);
  expect([...nodes[0].chains.values()][0].map(r=>r.id)).toEqual(["a","b"]);
});
test("finishing an event clears only its snapshot, including a late arrival on the next visit",()=>{
  const late=report("late","detour","08");
  const atOpen=[first,repeat];
  const completed=atOpen.reduce((p,s)=>record(p,s,Date.parse(date+"T14:00:00Z")),empty);
  expect(coverageIndex(atOpen,completed).get("incident")?.caughtUp).toBe(true);
  expect(coverageIndex([...atOpen,late],completed).get("incident")?.updates).toEqual([late]);
});
test("top selection does not repeat below and wires cannot promote a stage",()=>{
  const single=(id:string,hour:string)=>({...report(id,id,hour),episode:undefined});
  const rows=[repeat,single("mid","10"),single("last","16"),single("second","14"),single("third","13")];
  const ordered=todayRows(rows,coverageIndex([...rows,first],empty),true);
  expect(ordered.count).toBe(3);
  expect(ordered.rows.map(s=>s.id)).toEqual(["last","second","third","mid","b"]);
});

test("shared agency credits, untranslated copies and unknown origins remain inspectable",()=>{
  const base=first.sources[0];
  const story={...first,sources:[
    {...base,id:"x",joint_agencies:["Wire A","Wire B"]},
    {...base,id:"y",joint_agencies:["Wire B","Wire A"]},
    {...base,id:"z",origin:"unknown"},{...base,id:"q",origin:""},
    {...base,id:"context",context_only:true},
  ]};
  const graph=graphNodes(story,[{...repeat,sources:[story.sources[0]]}]);
  expect(graph[0].reports).toBe(4);
  expect(graph[0].chains.size).toBe(3);
  expect([...graph[0].chains.values()][0].map(s=>s.id)).toEqual(["x","y"]);
});
