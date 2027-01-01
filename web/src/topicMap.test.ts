import { expect, test } from "vitest";
import type { Story } from "./data";
import { editionTopic, topicIndex, topicMap } from "./topicMap";

function row(id:string, topic:string, tags:string[], event=id, date="2026-12-30"):Story {
  return {id,topic,tags,title:id,date,version:1,country:"IT",summary:"",sources:[],claims:[],timeline:[],
    episode:{key:event,step:id,rank:1}};
}

test("the edition map opens a single path and drops filtered or duplicate steps",()=>{
  const [a,b,c,d]=["a","b","c","d"].map(id=>row(id,"News",[]));
  const plan={day:a.date, items:[{lead:"a",members:["a"]},{lead:"b",members:["b"]},
    {lead:"c",members:["c"],related:{from:"c",to:"d",topic:"Trade"}}],
    connections:[{from:"a",to:"b",topic:"Housing"}]};
  const index=topicIndex([d,c,b,a],undefined,plan);
  const start=topicMap(index,{});
  expect(index.positions.get("b")).toBe(2);
  expect(index.positions.has("d")).toBe(false);
  const reordered = topicIndex([d,c,b,a],undefined,{...plan, items:[plan.items[0],plan.items[2],plan.items[1]]});
  expect([...reordered.positions.keys()]).toEqual(["a","b","c"]);
  expect(start.topic).toBe(editionTopic);
  expect(start.rows).toEqual([a,b]);
  expect(start.nodes.map(n=>n.key)).toEqual(["Housing","Trade"]);
  expect(topicMap(index,{topic:editionTopic,from:"Trade"}).rows).toEqual([c,d]);
  expect(topicMap(index,{topic:""}).rows).toHaveLength(4);
  expect(topicIndex([a,c,d],undefined,plan).paths.has("Housing")).toBe(false);
  expect(topicIndex([a,{...b,timeline:["a"]},c],undefined,plan).paths.size).toBe(0);
  expect(topicIndex([a,{...b,episode:a.episode}],undefined,plan).paths.size).toBe(0);
  const old=topicIndex([a,{...b,date:"2026-12-29"}],"2026-12-29",plan);
  expect(topicMap(old,{topic:editionTopic,from:"Housing"}).rows.map(s=>s.id)).toEqual(["b"]);
});

test("unconnected editions start with visible sections, not archive volume",()=>{
  const a = row("a","News",[]);
  a.insight = {impact:"other", check:{status:"",fact:"",checked_at:"",proofs:[]}, edition:{section:"Trade"}};
  const b = row("b","World",[]), c = row("c","World",[]);
  const old = row("old","Economy",["Markets"],"old","2026-12-29");
  const plan = {day:a.date, items:["a","b","hidden","c"].map(lead=>({lead,members:[lead]})), connections:[]};
  const index = topicIndex([old,c,b,a],undefined,plan);
  const start = topicMap(index,{});
  expect(index.paths.size).toBe(0);
  expect(start.topic).toBe(editionTopic);
  expect(start.nodes.map(n=>n.label)).toEqual(["Trade","World"]);
  expect(start.rows).toEqual([a]);
  expect(topicMap(index,{topic:editionTopic,from:"World"}).rows).toEqual([b,c]);
  expect(topicMap(index,{topic:"Markets"}).rows).toEqual([old]);
  expect(topicMap(topicIndex([a,old],old.date,plan),{}).rows).toEqual([old]);
  expect(topicMap(topicIndex([old],undefined,plan),{}).topic).toBe("Economy");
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
