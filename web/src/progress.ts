import { useEffect, useRef } from "react";
import type { Story } from "./data";
import type { Profile } from "./profile";

// A receipt identifies the exact generated article. Never sync its prose.
export type Checkpoint = { at: number; version: number; paragraph: number; article: boolean; receipt?:string };
export type Places = Record<string,Omit<Checkpoint,"article">>;
export type Positions = Record<string, Checkpoint>;
export function positions(raw: unknown): Positions {
  return Object.fromEntries(Object.entries((raw ?? {}) as Positions)
    .filter(([id,p])=>id && !Object.hasOwn(Object.prototype,id) && p && Number.isFinite(p.at) &&
      Number.isInteger(p.version) && Number.isInteger(p.paragraph) && p.paragraph >= 0 &&
      typeof p.article === "boolean")
    .sort((a,b)=>b[1].at-a[1].at).slice(0,100));
}
export function unfinished(profile: Profile, story: Story) {
  const local = profile.positions?.[story.id], remote=profile.places?.[story.id];
  const pos = remote && remote.version===story.version && (!local || local.version!==story.version || local.at<remote.at)
    ? {...remote,article:!!remote.receipt} : local;
  if(pos && pos.at<=(profile.clearAt??-1)) return;
  if (!profile.paused && pos?.version === story.version &&
    ![story.id,...(story.aliases ?? [])].some(id=>profile.read[id]?.at >= pos.at)) return pos;
}
// A metadata summary is an outlet and topic label, not a second passage.
export function titleOnlyPreview(story: Story) {
  return !!story.title.trim() && story.sources.length > 0 && !story.claims.length &&
    (!story.summary?.trim() || story.summary_kind === "metadata") &&
    story.sources.every(s => !s.text.trim());
}
export function nextStep(ms: number, _chars: number, end: boolean, _titleOnly = false) {
  if (end) return "finished";
  return ms >= 3000 ? "partial" : "preview";
}
export function useProgress(story: Story|undefined, blocked: boolean,
  report: (story:Story, pos:Checkpoint|null)=>void) {
  const latest = useRef({report, blocked});
  latest.current = {report, blocked};
  useEffect(()=>{
    if (!story) return;
    const target = story;
    let active = performance.now(), last = active, elapsed = 0, paragraph = -1;
    let first: Element | undefined, finished = false, previousVisible = false;
    let scrolled = -Infinity;
    function touch(event: Event) {
      active = performance.now();
      if (event.type === "scroll") scrolled = active;
    }
    function reset() { last = performance.now(); previousVisible = false; }
    const signals = ["pointerdown","scroll","keydown"];
    for(const name of signals) document.addEventListener(name,touch,true);
    document.addEventListener("visibilitychange", reset);
    window.addEventListener("blur", reset);
    window.addEventListener("focus", touch);
    function sample() {
      const now = performance.now(), delta = now-last;
      last = now;
      const pane = document.getElementById("story-title")?.closest("article");
      if (!pane || latest.current.blocked || document.hidden || !document.hasFocus() ||
          now-active > 30000 || delta>1500 || document.querySelector("dialog[open]") ||
          pane.querySelector(".back-research, .studio-info")) {
        previousVisible = false;
        return;
      }
      const answer = pane.querySelector("#story-answer");
      if (answer && (!answer.matches('[data-article="true"][data-latest="true"]') ||
          pane.querySelector('.studio[data-subset="true"]'))) {
        previousVisible = false;
        return;
      }
      const changes = pane.querySelector<HTMLElement>(".return-news");
      const titleOnly = !answer && !changes && titleOnlyPreview(target);
      const preview = changes ?? pane.querySelector<HTMLElement>(".desk-brief") ?? (!titleOnly && pane.querySelector<HTMLElement>(".dek"));
      const body = answer ? Array.from(pane.querySelectorAll<HTMLElement>('p[id^="answer-ref-text-"]'))
        : [preview || pane.querySelector<HTMLElement>("#story-title")!];
      // The summary and its earlier development form one preview. A later
      // revision notice or a generated article still has its own endpoint.
      const previous = !answer && !changes && pane.querySelector<HTMLElement>(".previous-development");
      if (previous) body.push(previous);
      if (!body.length) return;
      if (first !== body[0]) {
        first = body[0]; elapsed = 0; paragraph = -1; finished = false; previousVisible = false;
      }
      if (finished) return;
      const bounds = pane.getBoundingClientRect();
      const top = Math.max(bounds.top,0,pane.querySelector(".reading-bar")?.getBoundingClientRect().bottom ?? 0);
      const bottom = Math.min(innerHeight,bounds.bottom);
      const rects = body.map(el=>el.getBoundingClientRect());
      const index = rects.findIndex(r=>Math.min(bottom,r.bottom)-Math.max(top,r.top)>=12);
      if (index<0) { previousVisible=false; return; }
      const visible = answer ? index : 0;
      if (previousVisible) elapsed+=delta;
      previousVisible=true;
      const end=rects[rects.length-1];
      const atEnd=end.bottom<=bottom+1 && end.bottom>top;
      const step=nextStep(elapsed,0,atEnd);
      if(step==="finished") {
        finished=true;
        latest.current.report(target,null);
      } else if(step==="partial" && paragraph!==visible) {
        // Revealing Back scrolls the page upwards. Only rewind the saved
        // paragraph if the reader stays there after the scroll settles.
        if (visible < paragraph && now - scrolled < 350) return;
        paragraph=visible;
        latest.current.report(target,{at:Date.now(),version:target.version,paragraph,article:!!answer});
      }
    }
    const timer = window.setInterval(sample,500);
    let frame = requestAnimationFrame(sample);
    const schedule = () => { cancelAnimationFrame(frame); frame=requestAnimationFrame(sample); };
    document.addEventListener("scroll",schedule,true);
    window.addEventListener("resize",schedule);
    return ()=>{
      clearInterval(timer);
      cancelAnimationFrame(frame);
      document.removeEventListener("scroll",schedule,true);
      window.removeEventListener("resize",schedule);
      for(const name of signals) document.removeEventListener(name,touch,true);
      document.removeEventListener("visibilitychange",reset);
      window.removeEventListener("blur",reset);
      window.removeEventListener("focus",touch);
    };
  },[story?.id, story?.version]);
}
