import {renderToStaticMarkup} from "react-dom/server";
import {expect, test} from "vitest";
import {coverageIndex} from "./EventCoverage";
import {PreviousDevelopment} from "./EventGraph";
import {empty} from "./profile";
import type {Story} from "./data";

const date = "2026-03-01";
function step(id:string, hour:string, name=id):Story {
  const title = "Headline " + name;
  return {id, title, version:1, date, country:"IT", topic:"Transport", summary:"", claims:[], timeline:[],
    episode:{key:"bridge", step:name, rank:1},
    sources:[{id, title, date, published_at:date+"T"+hour+":00:00Z", outlet:id, origin:id, social:false,
      lang:"it", text:title, url:"https://example.org/"+id}]};
}

const closure = step("closure","08"), detour = step("detour","11"), reopened = step("reopened","15");
function render(story:Story, others:Story[], visible=[story,...others]) {
  const group = coverageIndex([story,...others],empty).get("bridge");
  return renderToStaticMarkup(<PreviousDevelopment story={story} events={visible} group={group}
    lang="en" open={()=>{}}/>);
}

test("the preceding step is relative to the opened story, ignoring reprints and background",()=>{
  const copy = step("wire","16","closure");
  const background = step("background","13");
  background.episode!.rank = 0;
  expect(render(reopened,[copy,closure,detour,background])).toContain(detour.title);
  expect(render(detour,[reopened,copy,closure])).toContain(closure.sources[0].url);
  expect(render(closure,[reopened,copy,detour])).toBe("");
});

test("never guess at the order or substitute an older story for missing context",()=>{
  expect(render(detour,[closure,step("other","08")])).toBe("");
  expect(render(detour,[closure,step("other","11")])).toBe("");
  expect(render(reopened,[closure,detour],[closure,reopened])).toBe("");
  expect(render(detour,[{...closure,title:detour.title}])).toBe("");
  for (const change of [{published_at:undefined},{clipped_title:true},{social:true},{local_only:true},
    {context_only:true},{url:""},{url:detour.sources[0].url}]) {
    expect(render(detour,[{...closure,sources:[{...closure.sources[0],...change}]}])).toBe("");
  }
});

test("corrections and conflicts keep the earlier headline in the full timeline",()=>{
  for (const status of ["conflict","correction"]) {
    const revision = step("amended","12","closure");
    revision.insight = {impact:"safety",check:{status, fact:revision.title, checked_at:date, proofs:[]}};
    expect(render(detour,[closure,revision])).toBe("");
  }
});
