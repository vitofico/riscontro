import {expect, test} from "vitest";
import {coverageIndex} from "./EventCoverage";
import {empty, restore, type Question} from "./profile";
import {preferences} from "./sync";
import {finishPart, minutes, readingPlan, readingText, resolveQuestion} from "./quiet";
import type {Story} from "./data";

const date="2026-03-01";
function step(id:string,hour:string,stage=id): Story {
  return {id,title:id,version:1,date,country:"IT",topic:"Transport",summary:"",timeline:[],claims:[],
    episode:{key:"rail",step:stage,rank:1},
    sources:[{id,outlet:"Rail",title:id,text:"The pass costs €29.",url:"",lang:"en",date,social:false,origin:"Rail",
      published_at:date+"T"+hour+":00:00Z"}]};
}
const first=step("launch","08"),copy=step("wire","15","launch"),sale=step("sale","11"),price=step("price","13");
const other={...step("other","16"),episode:undefined};
const read={...empty,read:{launch:{at:1,version:1,date,ids:["launch"]}}};
const rows=[other,copy,price,sale,first];

test("returning readers see only changes, in order, even after a reprint",()=>{
  const plan=readingPlan(rows,coverageIndex(rows,read),read);
  expect(plan.changes).toBe(true);
  expect(plan.parts).toHaveLength(1);
  expect(plan.parts[0].steps).toEqual([sale,price]);
  expect(plan.parts[0].members).toHaveLength(4);
  expect(minutes(plan)).toBe(1);
  const completed=finishPart(plan.parts[0],rows,read);
  expect(readingPlan(rows,coverageIndex(rows,completed),completed).parts[0].steps).toEqual([other]);
  expect(readingPlan([first,copy],coverageIndex([first,copy],read),read).parts).toEqual([]);
  expect(readingPlan([{...first,version:2}],new Map(),read).changes).toBe(true);
  expect(readingPlan(rows,coverageIndex(rows,read),{...read,paused:true}).changes).toBe(false);
  expect(readingText({...first,summary_kind:"metadata",summary:"3 reports"})).toBe(first.sources[0].text);
});
test("the introductory selection is finite, and a single sheet can reopen the whole timeline",()=>{
  expect(readingPlan(Array.from({length:9},(_,i)=>({...other,id:""+i})),new Map(),empty).parts).toHaveLength(5);
  const plan=readingPlan([price],coverageIndex(rows,read),read,true);
  expect(plan.parts[0].steps.map(s=>s.episode?.step)).toEqual(["launch","sale","price"]);
  expect(plan.changes).toBe(false);
});
test("a session cannot complete a newer edition, a long article or a paused history",()=>{
  const part=readingPlan(rows,coverageIndex(rows,read),read).parts[0];
  const profile={...read,positions:{sale:{version:1,at:Date.now(),paragraph:1,article:true}}};
  const edition=[first,sale,{...price,version:2}];
  expect(finishPart(part,edition,profile)).toEqual(profile);
  const paused={...read,paused:true};
  expect(finishPart(part,rows,paused)).toBe(paused);
});
const q:Question={kind:"price",event:"rail",id:"launch"};
const answered:Story={...price,insight:{impact:"policy",check:{fact:"pass",checked_at:date,proofs:[],status:"scored"},
  answers:[{kind:q.kind,quote:price.sources[0].text,source:"price"}]}};
test("an answer needs the selected event and the original visible quote",()=>{
  expect(resolveQuestion(q,[first,answered]).answer?.quote).toBe("The pass costs €29.");
  expect(resolveQuestion(q,[first,{...answered,episode:undefined}]).answer).toBeUndefined();
  for (const change of [{social:true},{context_only:true},{local_only:true},{text:"withdrawn"}])
    expect(resolveQuestion(q,[first,{...answered,sources:[{...price.sources[0],...change}]}]).answer).toBeUndefined();
  expect(resolveQuestion(q,[first,{...answered,insight:{...answered.insight!,check:{...answered.insight!.check,status:"conflict"}}}]).answer).toBeUndefined();
});
test("a later copy of the old price cannot replace the updated answer",()=>{
  const old="The pass costs €25.";
  const repeat={...copy,sources:[{...copy.sources[0],text:old}],
    insight:{...answered.insight!,answers:[{kind:"price",source:"wire",quote:old}]}};
  expect(resolveQuestion(q,[repeat,first,answered]).answer?.quote).toBe("The pass costs €29.");
});
test("questions are device-local and never enter the synchronized profile",()=>{
  const p=restore(undefined,JSON.stringify({...empty,questions:[q,null,{...q,kind:"invalid"}]}));
  expect(p.questions).toEqual([q]);
  expect(preferences(p,"en")).not.toHaveProperty("questions");
});
