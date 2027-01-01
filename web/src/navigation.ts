import type { KeyboardEvent } from "react";

export function moveFocus(event: KeyboardEvent<HTMLElement>) {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  const buttons = Array.from(event.currentTarget.querySelectorAll<HTMLButtonElement>(":scope > button:enabled")).filter(button=>
    !button.closest('[hidden],[inert],[aria-hidden="true"]') &&
    button.getClientRects().length>0 && getComputedStyle(button).visibility==="visible" &&
    getComputedStyle(button).opacity!=="0"
  );
  const at = buttons.indexOf(event.target as HTMLButtonElement);
  if (at < 0) return;
  const last = buttons.length - 1;
  const group=event.currentTarget;
  const vertical=group.getAttribute("aria-orientation")==="vertical";
  const style=getComputedStyle(group);
  const reverse=vertical ? style.flexDirection==="column-reverse" :
    (style.direction==="rtl") !== (style.flexDirection==="row-reverse");
  const arrows=vertical?["ArrowUp","ArrowDown"]:["ArrowLeft","ArrowRight"];
  if(reverse)arrows.reverse();
  const target = new Map([
    [arrows[0], at ? at - 1 : last], [arrows[1], at < last ? at + 1 : 0],
    ["Home", 0], ["End", last],
  ]).get(event.key);
  if (target !== undefined) {
    event.preventDefault();
    buttons[target].focus();
  }
}

let request = 0;
export function focusRegion(id: string) {
  const current = ++request;
  const trigger = document.activeElement;
  requestAnimationFrame(() => {
    if (current !== request) return;
    // A removed control leaves focus on the body. If the reader has
    // already picked another control, don't redirect their next keystroke.
    if (document.activeElement !== document.body && document.activeElement !== trigger) return;
    const target = document.getElementById(id) ?? document.getElementById("reading");
    target?.focus({preventScroll: true});
    if(!target)return;
    const rect=target.getBoundingClientRect();
    const margin=parseFloat(getComputedStyle(target).scrollMarginTop)||0;
    if(rect.top<margin||rect.bottom>innerHeight-16)target.scrollIntoView({block: "start"});
  });
}
