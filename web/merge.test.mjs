import {it,expect} from 'vitest';
import shared from "../android/app/src/test/resources/profile-merge.json";
import {merge,preferences} from "./src/sync";
it("reconciles mobile saves with web watch rules from the shared revision",()=>{
  const p=(s)=>preferences(s,"it");
  expect(merge(p(shared.base),p(shared.web),p(shared.mobile))).toEqual(p(shared.expected));
});
