import {expect, test} from "vitest";
import {empty, restore, type Question} from "./profile";
import {preferences} from "./sync";
import {resolveQuestion} from "./followedQuestions";
import type {Story} from "./data";

const date="2026-03-01";
function step(id:string,hour:string,stage=id): Story {
  return {id,title:id,version:1,date,country:"IT",topic:"Transport",summary:"",timeline:[],claims:[],
    episode:{key:"rail",step:stage,rank:1},
    sources:[{id,outlet:"Rail",title:id,text:"The pass costs €29.",url:"",lang:"en",date,social:false,origin:"Rail",
      published_at:date+"T"+hour+":00:00Z"}]};
}
const first=step("launch","08"),copy=step("wire","15","launch"),price=step("price","13");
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
