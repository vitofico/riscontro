import { expect, test } from "vitest";
import type { Story } from "./data";
import { archiveDay, editionPaths, editionTopic, pairLeads, topicIndex, topicMap } from "./topicMap";

function row(id:string, topic:string, tags:string[], event=id, date="2026-12-30"):Story {
  return {id,topic,tags,title:id,date,version:1,country:"IT",summary:"",sources:[],claims:[],timeline:[],
    episode:{key:event,step:id,rank:1}};
}

test("cached topic labels alone never create a path or move a headline",()=>{
  const rows=["a","b","c","d","e"].map(id=>row(id,"Trade",[]));
  const plan={day:rows[0].date,items:[
    {lead:"a",members:["a"]},{lead:"b",members:["b"],related:{from:"b",to:"d",topic:"Trade",explanation:"  "},
      continuation:{from:"d",to:"e",topic:"Trade",explanation:"Both measures cover imports."}},
    {lead:"c",members:["c"]}],connections:[{from:"a",to:"c",topic:"Trade"}]};
  expect(editionPaths(rows,plan)).toEqual([]);
  expect(pairLeads(rows.slice(0,3),plan,()=>false).ordered).toEqual(rows.slice(0,3));
  const index=topicIndex(rows,undefined,plan);
  expect(index.order).toEqual(rows.slice(0,3));
  expect(topicMap(index,{topic:""}).rows).toHaveLength(5);
});

test("a second optional pair needs an intact first pair and never adds to Today",()=>{
  const [a,b,c]=["a","b","c"].map(id=>row(id,"News",[]));
  const continuation={from:"b",to:"c",topic:"Trade",explanation:"Different import rules"};
  const plan={day:a.date, items:[{lead:"a",members:["a"],related:{from:"a",to:"b",topic:"Trade",explanation:"Duties on two products"},continuation}],connections:[]};
  const graph=(stories:Story[])=>topicIndex(stories,undefined,plan);
  const index=graph([c,b,a]);
  expect(index.order).toEqual([a]);
  const links=editionPaths([a,b,c],plan);
  expect(links.map(p=>[p.a.id,p.b.id])).toEqual([["a","b"],["b","c"]]);
  expect(index.paths).toHaveLength(1);
  expect(topicMap(index,{edge:links[1].key}).rows).toEqual([a,b,c]);
  expect(graph([b,c]).paths).toEqual([]);
  expect(graph([a,c]).paths).toEqual([]);
  expect(editionPaths([a,b,{...c,date:"2026-12-29"}],plan)).toHaveLength(1);
  expect(editionPaths([a,b,{...c,timeline:["b"]}],plan)).toHaveLength(1);
  continuation.to="a";
  expect(editionPaths([a,b,c],plan)).toHaveLength(1);
  continuation.from="a";continuation.to="c";
  expect(editionPaths([a,b,c],plan)).toHaveLength(1);
});

test("the edition map opens a single path and drops filtered or duplicate steps",()=>{
  const [a,b,c,d]=["a","b","c","d"].map(id=>row(id,"News",[]));
  const plan={day:a.date, items:[{lead:"a",members:["a"]},{lead:"b",members:["b"]},
    {lead:"c",members:["c"],related:{from:"c",to:"d",topic:"Trade",explanation:"Duties on two products"}}],
    connections:[{from:"a",to:"b",topic:"Housing",explanation:"Two rent limits"}]};
  const index=topicIndex([d,c,b,a],undefined,plan);
  const start=topicMap(index,{});
  expect(index.positions.get("b")).toBe(2);
  expect(index.positions.has("d")).toBe(false);
  const reordered = topicIndex([d,c,b,a],undefined,{...plan, items:[plan.items[0],plan.items[2],plan.items[1]]});
  expect([...reordered.positions.keys()]).toEqual(["a","b","c"]);
  expect(start.topic).toBe(editionTopic);
  expect(start.rows).toEqual([a,b]);
  expect(index.paths.map(p=>p.topic)).toEqual(["Housing","Trade"]);
  expect(start.path?.explanation).toBe("Two rent limits");
  expect(topicMap(index,{topic:editionTopic,edge:index.paths[1].key}).rows).toEqual([c,d]);
  expect(topicMap(index,{topic:""}).rows).toHaveLength(4);
  expect(topicIndex([a,c,d],undefined,plan).paths.map(p=>p.topic)).toEqual(["Trade"]);
  expect(topicIndex([a,{...b,timeline:["a"]},c],undefined,plan).paths).toHaveLength(0);
  expect(topicIndex([a,{...b,episode:a.episode}],undefined,plan).paths).toHaveLength(0);
  const old=topicIndex([a,{...b,date:"2026-12-29"}],"2026-12-29",plan);
  expect(topicMap(old,{topic:editionTopic,edge:index.paths[0].key}).rows.map(s=>s.id)).toEqual(["b"]);
});

test("unconnected editions avoid repeating the edition and retain the archive",()=>{
  const a = row("a","News",[]);
  a.insight = {impact:"other", check:{status:"",fact:"",checked_at:"",proofs:[]}, edition:{section:"Trade"}};
  const b = row("b","World",[]), c = row("c","World",[]);
  const old = row("old","Economy",["Markets"],"old","2026-12-29");
  const plan = {day:a.date, items:["a","b","hidden","c"].map(lead=>({lead,members:[lead]})), connections:[]};
  const index = topicIndex([old,c,b,a],undefined,plan);
  const start = topicMap(index,{});
  expect(index.paths).toHaveLength(0);
  expect(start.topic).toBe(editionTopic);
  expect(start.nodes).toEqual([]);
  expect(start.path).toBeUndefined();
  expect(start.rows).toEqual([]);
  expect(index.order).toEqual([a,b,c]);
  expect(topicMap(index,{topic:editionTopic,from:"World"}).rows).toEqual([]);
  expect(topicMap(index,{topic:"Markets"}).rows).toEqual([old]);
  expect(topicMap(topicIndex([a,old],old.date,plan),{}).rows).toEqual([old]);
  expect(topicMap(topicIndex([old],undefined,plan),{}).topic).toBe("Economy");
});

test("shared labels retain disjoint endpoints and keep each explanation with its own pair",()=>{
  const rows=["a","b","c","d","e"].map(id=>row(id,"News",[]));
  const plan={day:rows[0].date,items:rows.map(s=>({lead:s.id,members:[s.id]})),connections:[
    {from:"a",to:"b",topic:"Trade",explanation:"First pair"},
    {from:"d",to:"c",topic:"Trade",explanation:"Second pair"},
    {from:"b",to:"e",topic:"Trade",explanation:"Neighbor"},
    {from:"b",to:"a",topic:"Trade",explanation:"Reverse duplicate"},
  ]};
  const index=topicIndex(rows,undefined,plan);
  expect(index.paths.map(p=>p.explanation)).toEqual(["First pair","Neighbor","Second pair"]);
  const bridge=pairLeads(rows,plan,()=>false).pairs.get("c")!;
  expect(bridge.first.id).toBe("c");
  const map=topicMap(index,{edge:bridge.key});
  expect(map.path?.explanation).toBe("Second pair");
  expect(map.rows.map(s=>s.id)).toEqual(["d","c"]);
  expect(map.page).toBe(2);
  expect(map.pages).toBe(3);
  const filtered=topicIndex(rows.filter(s=>s.id!=="d"),undefined,plan);
  expect(topicMap(filtered,{edge:bridge.key}).rows.map(s=>s.id)).toEqual(["a","b"]);
  expect(filtered.paths.some(p=>p.key===bridge.key)).toBe(false);
});

test("a related item cannot introduce a group member, another date or an absent lead",()=>{
  const [a,b,c]=["a","b","c"].map(id=>row(id,"Trade",[]));
  const plan={day:a.date,items:[{lead:"a",members:["a","b"],related:{from:"a",to:"b",topic:"Trade",explanation:"Two import duties"}}],
    connections:[{from:"a",to:"c",topic:"Trade",explanation:"Two import duties"}]};
  expect(topicMap(topicIndex([a,b,c],undefined,plan),{}).rows).toEqual([]);
  plan.items[0].related.to="c";
  expect(topicMap(topicIndex([a,b,{...c,date:"2026-12-29"}],undefined,plan),{}).rows).toEqual([]);
  expect(topicIndex([b,c],undefined,plan).paths).toHaveLength(0);
});

test("only co-tagged stories establish connections, one per event",()=>{
  const index=topicIndex([
    row("a","Energy",["Energy","Economy","Economy"],"grid"),
    row("b","Economy",["Energy"],"grid"),
    row("c","Culture",[],"grid"),
    row("d","Energy",["Transport"]),
  ]);
  const map=topicMap(index,{});
  expect(map.topic).toBe("Energy");
  expect(map.nodes.map(n=>[n.key,n.count])).toEqual([["Economy",1],["Transport",1]]);
  expect(topicMap(index,{topic:"Economy",from:"Energy"}).rows.map(s=>s.id)).toEqual(["a"]);
  expect(topicMap(index,{topic:"Culture"}).nodes).toEqual([]);
});

test("date, translation, stale selections, pagination and sparse editions",()=>{
  const latest = row("latest","Energia",["Economia"],"one","2026-12-31");
  latest.topic_key="Energy";
  latest.tag_keys=["Economy"];
  const events=[latest,row("old","Energia",["A","B","C","D","E"])];
  const index=topicIndex(events,latest.date);
  expect(index.labels.get("Energy")).toBe("Energia");
  expect(topicMap(index,{topic:"Energy",from:"Economy"}).rows).toEqual([latest]);
  const old=topicIndex(events,"2026-12-30");
  expect(topicMap(old,{topic:"Energia",page:1}).nodes.map(n=>n.key)).toEqual(["E"]);
  const shared = topicMap(old, {topic:"Energia",from:"E",page:1});
  expect(shared.nodes.map(n=>n.key)).toEqual(["E","D"]);
  expect(shared.rows).toHaveLength(1);
  expect(topicMap(old,{topic:"Energy",from:"Economy"}).from).toBe("");
  expect(topicMap(topicIndex([row("a","Science",[])]),{}).nodes[0].label).toBe("Science");
  expect(topicMap(topicIndex([]),{}).rows).toEqual([]);
});

test("an unlinked event compares two actual headlines and opens one lead",()=>{
  const a=row("a","News",[]), b=row("b","News",[]), c=row("c","News",[]);
  const report={id:"aa",title:"First title",url:"https://example.org/a",outlet:"Daily",origin:"Wire",lang:"en",date:a.date,text:"",social:false};
  const late=new Date(2026,11,30,0,15);
  expect(archiveDay({...a,date:"2026-12-29",sources:[{...report,date:"2026-12-29",published_at:late.toISOString()}]})).toBe("2026-12-30");
  const other={...report,id:"bb",title:"Second title",url:"https://example.org/b",outlet:"Post"};
  a.sources=[report]; b.sources=[other]; c.sources=[other];
  const plan={day:a.date,items:[{lead:"a",members:["a","b"]}],connections:[]};
  const index=topicIndex([c,b,a],undefined,plan);
  expect(index.comparisons.get("a")).toEqual([report,other]);
  expect(topicMap(index,{}).rows).toEqual([a]);
  expect(topicIndex([c,a],undefined,plan).comparisons.size).toBe(0);
  for (const flags of [{outlet:"DAILY"},{lang:"it"},{title:"first TITLE"},{context_only:true},{social:true},
    {clipped_title:true},{update_only:true},{retrospective:true},{local_only:true},{url:""}]) {
    expect(topicIndex([a,{...b,sources:[{...other,...flags}]}],undefined,plan).comparisons.size).toBe(0);
  }
  expect(topicMap(topicIndex([a,{...b,date:"2026-12-29"},c]),{topic:""}).rows.map(r=>r.date)).toEqual([a.date,a.date,"2026-12-29"]);
});

function covered(id:string) {
  const story=row(id,"Trade",["Transport"]);
  story.sources=[{id:"s"+id,title:"Headline "+id,lang:"en",url:"https://example.org/"+id,
    social:false,date:story.date,text:"",outlet:"Press "+id,origin:"Wire"}];
  return story;
}

test("event edges cite the exact visible originals in both directions, never the first replacement",()=>{
  const a=covered("a"), b=covered("b"), c=covered("c");
  const source=a.sources[0];
  const bridge={from:"a",to:"b",from_source:"sa",to_source:"sb",topic:"Trade",explanation:"Different trade rules"};
  const plan={day:a.date, items:[{lead:"a",members:["a"]},{lead:"b",members:["b"]}],connections:[bridge]};
  const edges=()=>topicIndex([a,b,c],undefined,plan).network;
  a.sources=[c.sources[0],source];
  expect(edges().get("e:a")?.[0].here.source).toBe(source);
  expect(edges().get("e:b")?.[0].there.source).toBe(source);
  expect(edges().get("e:c")).toEqual([]);
  for(const flags of [{id:"new"},{context_only:true},{clipped_title:true},{local_only:true},
      {social:true},{retrospective:true},{title:""},{url:b.sources[0].url}]) {
    a.sources=[c.sources[0],{...source,...flags}];
    expect(edges().get("e:a")).toEqual([]);
    expect(edges().get("e:b")).toEqual([]);
  }
});

test("only reciprocal timeline links carry context and preserve direction across a multi-hop path",()=>{
  const a=covered("a"), b=covered("b"), c=covered("c");
  a.timeline=["b"]; b.timeline=["a","c"]; c.timeline=["b"];
  a.links=[{id:"b",kind:"follow-up",reason:"budget",source:"sa"}];
  b.links=[{id:"a",kind:"background",reason:"budget",source:"sb"},
    {id:"c",kind:"reaction",reason:"truce",source:"sb"}];
  c.links=[{id:"b",kind:"background",reason:"truce",source:"sc"}];
  const network=()=>topicIndex([a,b,c]).network;
  expect(network().get("e:a")?.map(e=>[e.target.key,e.kind])).toEqual([["e:b","follow-up"]]);
  expect(network().get("e:b")?.map(e=>e.kind).sort()).toEqual(["background","reaction"]);
  expect(network().get("e:c")?.[0].there.story).toBe(b);
  b.timeline=["c"];
  expect(network().get("e:a")).toEqual([]);
  b.timeline=["a","c"]; a.links[0].reason="topic";
  expect(network().get("e:a")).toEqual([]);
  a.links[0].reason="budget"; a.episode={...b.episode!,step:"other"};
  expect(network().get("e:b")?.map(e=>e.target.key)).toEqual(["e:c"]);
});
