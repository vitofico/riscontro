import { expect, test } from "vitest";
import type { Story } from "./data";
import { topicIndex, topicMap } from "./topicMap";

function row(id:string, topic:string, tags:string[], event=id, date="2026-12-30"):Story {
  return {id,topic,tags,title:id,date,version:1,country:"IT",summary:"",sources:[],claims:[],timeline:[],
    episode:{key:event,step:id,rank:1}};
}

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
