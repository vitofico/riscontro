import {it, expect, vi} from "vitest";
import {sharePoll,fetchProfile} from "./sync";
it("shares periodic checks only for the same account and revision",async()=>{
  let tail=Promise.resolve();
  const storage=new Map();
  vi.stubGlobal("navigator",{locks:{request:(_:string,f:()=>Promise<void>)=>tail=tail.then(f)}});
  vi.stubGlobal("localStorage",{getItem:storage.get.bind(storage),setItem:storage.set.bind(storage)});
  const poll=vi.fn(async()=>true);
  const clean=()=>false;
  try{
    await Promise.all([1,2,3].map(()=>sharePoll("a",()=>4,poll,clean)));
    expect(poll).toHaveBeenCalledTimes(1);
    await sharePoll("b",()=>4,poll,clean);
    await sharePoll("a",()=>3,poll,clean);
    expect(poll).toHaveBeenCalledTimes(3);
    // Unsent edits do not wait for the poll of another tab.
    await sharePoll("b",()=>4,poll,clean);
    expect(poll).toHaveBeenCalledTimes(3);
    await sharePoll("b",()=>4,poll,()=>true);
    expect(poll).toHaveBeenCalledTimes(4);
    const known={revision:3,profile:null};
    const api=vi.fn().mockResolvedValue({revision:3,unchanged:true});
    expect(await fetchProfile(api,known)).toBe(known);
    expect(api).toHaveBeenCalledWith("me/profile?since=3");
  } finally { vi.unstubAllGlobals(); }
});
