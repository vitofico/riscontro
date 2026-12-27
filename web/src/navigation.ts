import type { KeyboardEvent } from "react";

export function moveFocus(event: KeyboardEvent<HTMLElement>) {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  const buttons = Array.from(event.currentTarget.querySelectorAll<HTMLButtonElement>(":scope > button:enabled"));
  const at = buttons.indexOf(event.target as HTMLButtonElement);
  if (at < 0) return;
  const last = buttons.length - 1;
  const target = new Map([
    ["ArrowLeft", at ? at - 1 : last], ["ArrowRight", at < last ? at + 1 : 0],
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
  requestAnimationFrame(() => {
    if (current !== request) return;
    const target = document.getElementById(id) ?? document.getElementById("reading");
    target?.focus({preventScroll: true});
    target?.scrollIntoView({block: "start"});
  });
}
