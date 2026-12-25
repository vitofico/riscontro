import {describe,expect,it} from "vitest";
import {angles,library,citedText,matchText} from "./Studio";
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
  it("provides distinct editorial options and questions in every language",()=>{
    for(const l of Object.values(studio)){
      expect(new Set(angles.map(k=>l[k])).size).toBe(15);
      expect(new Set(library.map(k=>l[k])).size).toBe(12);
    }
  });
});
