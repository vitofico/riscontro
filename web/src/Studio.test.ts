import {describe,expect,it} from "vitest";
import {filters,citedText,matchText} from "./Studio";
import {studio} from "./studioCopy";
import type {Article,Claim} from "./data";

describe("reading tools",()=>{
  const a={id:"a",title:"First",url:"https://example.org/a",outlet:"One"} as Article;
  const b={...a,id:"b",outlet:"Two",url:"javascript:alert(1)"};
  const claims:Claim[]=[{text:"2026",kind:"overview",sources:["b","a"]},
    {text:"Parco",kind:"emphasis",sources:["a"]}];
  it("numbers references in order of appearance and drops unsafe links",()=>{
    const result=citedText(claims,[a,b]);
    expect(result).toContain("2026 [1] [2]");
    expect(result).toContain("Parco [2]");
    expect(result).not.toContain("javascript");
    expect(citedText(claims,[a])).toBe("");
    expect(citedText(claims,[a,{...b,local_only:true}])).toBe("");
  });
  it("combines citation, mark, number and text filters",()=>{
    expect(matchText(claims[0],"","b","figures",false)).toBe(true);
    expect(matchText(claims[0],"","b","single",false)).toBe(false);
    expect(matchText(claims[1],"PARCO","a","marked",true)).toBe(true);
    expect(matchText(claims[1],"PARCO","b","marked",true)).toBe(false);
  });
  it("provides distinct reading filters in every language",()=>{
    for(const l of Object.values(studio)){
      expect(new Set(filters.map(k=>l[k])).size).toBe(filters.length);
    }
  });
});

it("distinguishes publication counts from distinct reporting and folds accents",()=>{
  const claim:Claim={kind:"overview",text:"Sánchez",sources:["x","y"]};
  const first={id:"x",outlet:"One",origin:"Wire"} as Article;
  const second={...first,id:"y",outlet:"Two"};
  const eligible=(other:Article)=>matchText(claim,"sanchez","","independent",false,[first,other]);
  expect(eligible(second)).toBe(false);
  expect(eligible({...second,origin:"Desk"})).toBe(true);
  expect(eligible({...second,origin:"Desk",primary:true})).toBe(false);
  expect(matchText(claim,"sanchez","","multi",false)).toBe(true);
});
