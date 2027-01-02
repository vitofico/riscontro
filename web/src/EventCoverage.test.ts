import { eventReports, FolioStory, reportSections } from "./Folio";
import { ReportTree } from "./ReportTree";
import { eventTopic, topicIndex, topicMap, pairLeads } from "./topicMap";
import { graphNodes, singleBackground } from "./EventGraph";
import { sectionLabel } from "./evidence";
import { Verification } from "./Verification";
import { catchUp, editorialStories, todayRows, TopicLinks } from "./Today";
import {createElement} from "react";
import {renderToStaticMarkup} from "react-dom/server";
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
test("only explicit visible background can replace a two-story timeline",()=>{
  const prior={...first,episode:undefined};
  const link={id:"a",kind:"background",reason:"coverage"};
  const news={...repeat,episode:undefined,timeline:["a"],links:[link]};
  expect(singleBackground(news,[prior])).toBe(prior);
  expect(singleBackground(news,[])).toBeUndefined();
  expect(singleBackground(news,[first])).toBeUndefined();
  expect(singleBackground({...news,links:[{...link,kind:"related"}]},[prior])).toBeUndefined();
  expect(singleBackground({...news,timeline:["a","c"]},[prior])).toBeUndefined();
  expect(singleBackground({...news,history_gap:true},[prior])).toBeUndefined();
  expect(singleBackground(news,[{...prior,sources:[{...prior.sources[0],local_only:true}]}])).toBeUndefined();
});
test("a long lead leaves a long publisher excerpt in the reader and keeps updates",()=>{
  const summary="The change will affect households across the region. ".repeat(4).trim();
  const title="Regional transport ".repeat(6).trim();
  const show=(headline:string,text:string,change?:string)=>renderToStaticMarkup(createElement(FolioStory,{
    story:{...first,title:headline,summary:text},events:[first],lang:"en",index:0,hidden:false,read:false,
    change,open:()=>{},map:()=>{}
  }));
  expect(show(title,summary)).not.toContain(summary);
  expect(show(title,summary,"Service resumed")).toContain("Service resumed");
  expect(show(title,"Monday only.")).toContain("Monday only.");
  expect(show("Transport changes",summary)).toContain(summary);
});
test("the cover keeps the credited summary next to one direct link and hides it on sensitive rows",()=>{
  const summary="Another source · b — The line reopens on Friday.";
  const show=(hidden:boolean)=>renderToStaticMarkup(createElement(FolioStory,{
    story:{...first,summary},events:[first],lang:"en",index:0,hidden,read:false,
    related:{key:"edge",topic:"Transport"},open:()=>{},map:()=>{}
  }));
  expect(show(false)).toContain(summary);
  expect(show(false)).toContain("Related · Transport");
  expect(show(false)).not.toContain("folio-bridge");
  expect(show(true)).not.toContain("Transport");
  expect(show(true)).not.toContain(summary);
});
test("event reports include visible edition members, never topic peers or private evidence",()=>{
  const extra={...repeat,episode:undefined};
  const topic=report("c","vote","12");
  topic.episode=undefined;
  const index={day:date,items:[{lead:"a",members:["a","b","absent"]},{lead:"c",members:["c"]}],
    connections:[{from:"a",to:"c",topic:"Trade"}]};
  extra.sources=[...extra.sources,first.sources[0],{...first.sources[0],id:"internal",local_only:true},
    {...first.sources[0],id:"external",context_only:true},{...first.sources[0],id:"post",social:true}];
  expect(eventReports(first,[first,extra,topic],index).map(r=>r.id)).toEqual(["a","b"]);
  expect(eventReports(first,[first,topic],index).map(r=>r.id)).toEqual(["a"]);
  expect(first.sources).toHaveLength(1);
});

test("inline connections pair visible peers without promoting extras or moving completed rows up",()=>{
  const rows=["a","b","c","d","e"].map(id=>({...first,episode:undefined,id}));
  const index={day:date,items:rows.map(s=>({lead:s.id,members:[s.id]})),
    connections:[{from:"a",to:"d",topic:"Trade",explanation:"Duties on two products"},
      {from:"d",to:"e",topic:"Policy",explanation:"Changes to import rules"}]};
  const paired=pairLeads(rows,index,()=>false);
  expect(paired.ordered.map(s=>s.id)).toEqual(["a","d","b","c","e"]);
  expect(paired.pairs.get("a")?.last.id).toBe("d");
  expect(paired.pairs.get("d")?.first.id).toBe("a");
  expect(pairLeads(rows,index,s=>s.id==="d").pairs.size).toBe(0);
  expect(pairLeads(rows.slice(0,3),index,()=>false).ordered).toEqual(rows.slice(0,3));
});
test("comparison prose stays ungraded and disappears with a revised or unavailable source",()=>{
  const source={...first.sources[0],url:"https://example.test/a",text:"A second account."};
  const check={revision:2,status:"unknown",fact:"New report",checked_at:date,
    comparison:source.id,comparison_passage:source.text,proofs:[]};
  const render=(sources:Story["sources"])=>renderToStaticMarkup(createElement(Verification,
    {check,lang:"en",sources}));
  expect(render([source])).toContain(source.text);
  expect(render([source])).not.toContain("/5");
  for(const hidden of [[],[{...source,context_only:true}],[{...source,social:true}],
    [{...source,local_only:true}],[{...source,text:source.text+" Correction."}]]) {
    expect(render(hidden)).not.toContain(source.text);
  }
});
test("returning readers see changes only against a completed visible step",()=>{
  const updated:Story={...repeat,insight:{impact:"policy",edition:{previous:first.id,detail:"Talks resume."},
    check:{status:"unknown",fact:repeat.title,proofs:[],checked_at:date}}};
  const seen=record(empty,first);
  expect(catchUp(updated,[first],seen,"en")).toBe("New in this report · Talks resume.");
  expect(catchUp(updated,[],seen,"en")).toBeUndefined();
  expect(catchUp(updated,[first],{...seen,paused:true},"en")).toBeUndefined();
  expect(catchUp(updated,[{...first,version:2}],seen,"en")).toBeUndefined();
  const read=record(seen,updated);
  expect(catchUp(updated,[first],read,"en")).toBeUndefined();
  expect(catchUp({...updated,version:2,sources:[...updated.sources,...first.sources]},[first],read,"en")).toBe("New reporting · a");
});
test("a cross-report rating requires the same visible proof, including after a correction",()=>{
  const source={...first.sources[0],url:"https://example.test/a",text:"A new dispatch."};
  const check={revision:2,status:"scored",level:1,fact:"New report",checked_at:date,
    excerpt:{source:"a",passage:source.text},proofs:[{source:"a",passage:source.text,basis:"report",translated:false}]};
  const render=(sources:Story["sources"])=>renderToStaticMarkup(createElement(Verification,
    {check,lang:"en",sources:[],events:[{...first,sources}]}));
  expect(render([source])).toContain("1/5");
  for (const hidden of [[],[{...source,local_only:true}],[{...source,text:source.text+" Correction."}]]) {
    expect(render(hidden)).not.toContain("1/5");
    expect(render(hidden)).not.toContain(source.text);
  }
});
test("the shield links to the claim originals while the event keeps its other reports",()=>{
  const story:Story={...first,sources:[{...first.sources[0],url:"https://example.test/one"}],
    insight:{impact:"other",check:{fact:first.title,status:"unknown",revision:2,proofs:[],checked_at:date}}};
  const sibling={...repeat,sources:[{...repeat.sources[0],url:"https://example.test/two"}]};
  const html=renderToStaticMarkup(createElement(FolioStory,{
    story,events:[story,sibling],lang:"en",index:0,hidden:false,read:false,open:()=>{},map:()=>{}
  }));
  const proof=html.split("</dialog>")[0];
  expect(proof).toContain("https://example.test/one");
  expect(proof).not.toContain("https://example.test/two");
  expect(html.split("</dialog>")[1]).toContain("https://example.test/two");
});
test("five outlets show partial evidence, available excerpts and shared origins, never a vote",()=>{
  const sources=Array.from({length:5},(_,i)=>({...first.sources[0],id:String(i),outlet:"Paper "+i,
    title:"Report "+i,text:i===0 ? "Report 0" : "Excerpt "+i,
    url:"https://example.test/"+i,origin:i<2?"Wire":"Desk "+i}));
  const check={revision:2,status:"unknown",fact:"Il ponte riapre lunedì",gap:"partial" as const,
    reason:"Manca la data di riapertura.",proofs:[],checked_at:date};
  const html=renderToStaticMarkup(createElement(Verification,{check,shield:true,lang:"it",
    sources:[...sources,...["local_only","context_only","social"].map(flag=>({...sources[0],id:flag,[flag]:true}))]}));
  for (const label of ["Riscontro parziale",check.reason,"Articoli originali · 5","Con estratto · 4",
    "Origini dei resoconti · 4","Solo titolo"]) expect(html).toContain(label);
  expect(html).not.toMatch(/Non valutata|[1-5]\/5/);
});
test("shields keep the specific evidence gap and give priority to scores and warnings",()=>{
  const show=(extra:Partial<NonNullable<Story["insight"]>["check"]>)=>renderToStaticMarkup(createElement(Verification,{
    shield:true,lang:"en",sources:first.sources,
    check:{revision:2,status:"unknown",fact:first.title,proofs:[],checked_at:date,gap:"partial",...extra}
  })).split("</button>")[0];
  expect(show({gap:"missing"})).toContain("Headline only");
  expect(show({gap:"figure"})).toContain("Figure missing");
  expect(show({gap:undefined})).toContain("Unrated");
  expect(show({status:"scored",level:2})).toContain("2/5");
  expect(show({status:"conflict"})).toContain("Conflicting accounts");
  expect(show({status:"scored",level:2,excerpt:{source:"gone",passage:"Withdrawn"}})).toContain("Unrated");
});
test("the section label shows a repeated country and topic once",()=>{
  expect(sectionLabel(first,"en")).toBe("World");
  expect(sectionLabel({...first,confidence:"low",topic:"Meteo"},"it")).toBe("Meteo");
  expect(sectionLabel({...first,topic:" world "},"en")).toBe("World");
  expect(sectionLabel({...first,topic:"Trade"},"en")).toBe("World · Trade");
});
test("an alternative headline is visible for comparison only while the report is available",()=>{
  const sources=[{...first.sources[0],url:"https://example.test/one",title:"A second headline"}];
  const check={revision:2,status:"unknown",fact:"A different title",proofs:[],comparison:sources[0].id,checked_at:date};
  const show=(rows:Story["sources"])=>renderToStaticMarkup(createElement(Verification,{check,sources:rows,lang:"en"}));
  expect(show(sources)).toContain("Headline for comparison");
  const passage="The second outlet gives a different account.";
  const compare=(text:string)=>renderToStaticMarkup(createElement(Verification,{
    check:{...check,comparison_passage:passage},sources:[{...sources[0],text}],lang:"en"
  }));
  expect(compare(passage)).toContain("Compare the wording");
  expect(compare(passage)).not.toContain("Headline for comparison");
  expect(compare("Revised")).toContain("Headline for comparison");
  expect(compare("Revised")).not.toContain(passage);
  expect(show(sources)).toContain("Unrated");
  expect(show([])).not.toContain("Headline for comparison");
  expect(show([{...sources[0],local_only:true}])).not.toContain("A second headline");
});
test("the excerpt and its explanation depend on the same visible public report",()=>{
  const source={...repeat.sources[0],url:"https://example.test/two",text:"A separate dispatch"};
  const check={revision:2,status:"unknown",fact:"A different title",proofs:[],reason:"Missing figure",
    excerpt:{source:source.id,passage:source.text,reason:"Same outlet"},checked_at:date};
  const show=(events:Story[],status="unknown")=>renderToStaticMarkup(createElement(Verification,
    {check:{...check,status},sources:first.sources,events,lang:"en"}));
  const visible=[{...repeat,sources:[source]}];
  expect(show(visible)).toContain("A separate dispatch");
  expect(show(visible)).toContain("Same outlet");
  expect(show(visible)).toContain("Unrated");
  const alreadyShown=renderToStaticMarkup(createElement(Verification,
    {check,sources:[source],shownText:source.text,lang:"en"}));
  expect(alreadyShown).toContain("Source excerpt");
  expect(alreadyShown).not.toContain(source.text);
  expect(show(visible,"conflict")).not.toContain("A separate dispatch");
  expect(show([])).toContain("Missing figure");
  for (const flags of [{local_only:true},{social:true},{context_only:true},{retrospective:true},{text:"Revised"},{url:""}]) {
    const markup=show([{...repeat,sources:[{...source,...flags}]}]);
    expect(markup).not.toContain("A separate dispatch");
    expect(markup).not.toContain("Same outlet");
  }
});
test("topic paths never show hidden sources or fill an extra slot",()=>{
  const other={...report("other","update","12"),episode:undefined};
  const edition={day:date,items:[{lead:"a",members:["a"],related:{from:"a",to:"other",topic:"Housing",explanation:"Two rent limits"}}],connections:[]};
  const render=(events:Story[],story=first)=>renderToStaticMarkup(
    createElement(TopicLinks,{edition,events,story,open:()=>{}}));
  expect(render([first,other])).toContain("Housing");
  expect(render([first,other],other)).toContain("Housing");
  expect(render([other],other)).toBe("");
  expect(render([first])).toBe("");
  expect(render([first,other],{...first,timeline:["other"]})).toBe("");
  expect(editorialStories([other,first],new Map(),edition)).toEqual([first]);
});
test("another outlet covering the same step cannot displace the edition's language",()=>{
  const local={...first,sources:[{...first.sources[0],lang:"es"}]};
  const wire={...repeat,sources:[{...repeat.sources[0],lang:"de"}]};
  const rows=[wire,local], groups=coverageIndex(rows,empty);
  expect(groupStories(rows,groups,empty,false,true)).toEqual([wire]);
  expect(groupStories(rows,groups,empty,false,true,new Set([local.id]))).toEqual([local]);
  expect(groups.get("incident")?.articles).toBe(2);
});
test("the archive's latest stage cannot displace a newer edition lead with yesterday's response",()=>{
  const response=report("response","response","15");
  const lead={...repeat,date:"2026-03-02"};
  const rows=[response,first,lead];
  const groups=coverageIndex(rows,empty);
  expect(groupStories(rows,groups,empty,false,true)).toEqual([response]);
  expect(groupStories(rows,groups,empty,false,true,new Set([lead.id]))).toEqual([lead]);
  expect(groupStories(rows,groups,empty,false,true,new Set([first.id]))).toEqual([response]);
});
test("a large group previews one public report per other development without losing coverage",()=>{
  const newer=report("new","response","13");
  const foreign=report("foreign","response","14");
  foreign.sources[0].lang="fr";
  const privateReport=report("hidden","evacuation","16");
  privateReport.sources[0].local_only=true;
  const rows=[first,repeat,report("old","response","12"),newer,foreign,privateReport,
    report("analysis","coverage","15",0),report("reopen","reopened","11")];
  const all=eventReports(first,rows);
  const parts=reportSections(first,rows,all,"en");
  expect(parts.lead.map(r=>r.id)).toEqual(["a"]);
  expect(parts.changes.map(r=>r.id)).toEqual(["new","reopen"]);
  expect(parts.rest.map(r=>r.id)).toEqual(["b","old","foreign","analysis"]);
  expect(all.map(r=>r.id)).toEqual(["a","b","old","new","foreign","analysis","reopen"]);
});
test("the finite edition uses server order with local episode representatives and no filler",()=>{
  const single={...report("c","update","12"),episode:undefined};
  const groups=coverageIndex([first,repeat,single],empty);
  const selection={day:date,items:[{lead:"c",members:["c"]},{lead:"a",members:["a","b"]}],connections:[]};
  expect(editorialStories([repeat,single],groups,selection)).toEqual([single,repeat]);
  expect(editorialStories([single],new Map(),selection)).toEqual([single]);
  expect(editorialStories([repeat,single],groups,{...selection,items:selection.items.slice(0,1)})).toEqual([single]);
  expect(editorialStories([repeat,single],groups)).toEqual([repeat,single]);
});
test("overnight updates stay in the archive and do not reopen a dated edition",()=>{
  const next={...report("next","response","15"),date:"2026-03-02"};
  const rows=[next,first];
  const index=coverageIndex(rows,empty,date);
  expect(groupStories(rows,index,empty,false,true)).toEqual([first]);
  expect(index.get("incident")?.members).toContain(next);
  expect(coverageIndex(rows,profile,date).get("incident")?.caughtUp).toBe(true);
  expect(groupStories(rows,coverageIndex(rows,profile),profile,false,true)).toEqual([next]);
});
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

test("the event map uses visible membership, preserves the first account and links only to originals",()=>{
  const other={...report("other","strike","14"),episode:undefined,timeline:["a"]};
  const source={...first.sources[0],url:"https://example.org/a"};
  const lead={...first,sources:[source,{...source,id:"social",social:true},{...source,id:"context",context_only:true}]};
  const wire={...repeat,sources:[{...repeat.sources[0],origin:"a",url:"javascript:void(0)"},source]};
  const next=report("c","response","12");
  const hidden={...repeat,id:"hidden",sources:[{...source,id:"private",local_only:true}]};
  const index=topicIndex([other,next,wire,lead,hidden]);
  const map=topicMap(index,{topic:eventTopic});
  expect(map.pages).toBe(2);
  expect(index.roots[0].lead).toBe(lead);
  expect(map.rows).toEqual([next,wire,lead]);
  expect(topicMap(index,{topic:eventTopic,edge:"s:other"}).rows).toEqual([other]);
  const html=renderToStaticMarkup(createElement(ReportTree,{lead,members:map.rows,lang:"en",open:()=>{}}));
  expect(html.match(/class="tree-origin"/g)).toHaveLength(2);
  expect(html.match(/class="tree-report"/g)).toHaveLength(3);
  expect(html.match(/href="[^"]+"/g)).toEqual(['href="https://example.org/a"']);
  expect(html).not.toContain("javascript:");
  expect(html.indexOf('data-story="a"')).toBeLessThan(html.indexOf('data-story="c"'));
});

test("explicit edition membership joins unclassified reports without pulling in absent or conflicting events",()=>{
  const lead={...first,episode:undefined}, wire={...repeat,episode:undefined};
  const other=report("d","other","12");
  const plan={day:date,items:[{lead:"a",members:["a","b","d","missing"]}],connections:[]};
  const index=topicIndex([lead,wire,other],undefined,plan);
  expect(topicMap(index,{topic:eventTopic}).rows).toEqual([wire,lead]);
  expect(topicIndex([wire,other],undefined,plan).roots).toHaveLength(2);
});
