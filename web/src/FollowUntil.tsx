import { useId, useState } from "react";
import type { Language } from "./data";
import { editionCopy } from "./editionCopy";

/** The last day of a follow. A date that is past or incomplete is not saved. */
export function FollowUntil({ label, lang, today, until, change }: {
  label: string; lang: Language; today: string; until: string; change: (until: string) => void;
}) {
  const [draft, setDraft] = useState<string>();
  const [refused, refuse] = useState(false);
  const id = useId();
  return <>
    <label>
      {label}
      <input type="date" min={today} max="9999-12-31" value={draft ?? until}
        aria-invalid={refused} aria-describedby={refused ? id : undefined}
        onChange={(e) => {
          const { value, validity } = e.target;
          setDraft(validity.valid ? undefined : value);
          if (!validity.valid) return;
          refuse(false);
          if (value !== until) change(value);
        }}
        onBlur={(e) => refuse(draft !== undefined && !e.target.validity.valid)}/>
    </label>
    {refused && <small id={id} role="alert">{editionCopy(lang)("followPast")}</small>}
  </>;
}
