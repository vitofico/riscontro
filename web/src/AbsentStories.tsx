import { useRef, type ReactNode } from "react";
import { dateLabel, type Language } from "./data";
import { focusRegion } from "./navigation";

const copy = {
  saved: [
    "Notizie salvate assenti da questa edizione",
    "Saved stories missing from this edition",
    "Noticias guardadas ausentes de esta edición",
    "Articles enregistrés absents de cette édition",
    "Gespeicherte Artikel, die in dieser Ausgabe fehlen",
  ],
  savedNote: [
    "Potrebbero essere scadute o escluse dalle fonti selezionate.",
    "They may have expired or a source may be filtered out.",
    "Pueden haber caducado o su fuente puede estar filtrada.",
    "Ils ont pu expirer ou leur source être filtrée.",
    "Sie sind eventuell abgelaufen oder ihre Quelle ist ausgeblendet.",
  ],
  following: [
    "Storie seguite senza articoli attuali",
    "Followed stories with no current reports",
    "Noticias seguidas sin artículos actuales",
    "Sujets suivis sans article actuel",
    "Gefolgte Themen ohne aktuelle Berichte",
  ],
  followingNote: [
    "Tornano nell’elenco quando esce un nuovo articolo.",
    "They return to the list when a new report appears.",
    "Vuelven a la lista cuando aparece un nuevo artículo.",
    "Ils reviennent dans la liste dès qu’un nouvel article paraît.",
    "Sie erscheinen wieder in der Liste, sobald ein neuer Bericht vorliegt.",
  ],
  unknown: ["Data non disponibile", "Date not available", "Fecha no disponible", "Date non disponible", "Datum nicht verfügbar"],
  lastRead: ["Ultima lettura", "Last read", "Última lectura", "Dernière lecture", "Zuletzt gelesen"],
  remove: ["Rimuovi", "Remove", "Quitar", "Retirer", "Entfernen"],
  removeAll: ["Rimuovi tutte", "Remove all", "Quitar todas", "Tout retirer", "Alle entfernen"],
  unfollow: ["Non seguire più", "Unfollow", "Dejar de seguir", "Ne plus suivre", "Nicht mehr folgen"],
  unfollowAll: ["Non seguirne più nessuna", "Unfollow all", "Dejar de seguir todas", "Ne plus en suivre aucun", "Keinem mehr folgen"],
  confirm: [
    "Rimuovere tutte le voci di questo elenco?",
    "Remove every entry in this list?",
    "¿Quitar todas las entradas de esta lista?",
    "Retirer toutes les entrées de cette liste ?",
    "Alle Einträge dieser Liste entfernen?",
  ],
} satisfies Record<string, [string, string, string, string, string]>;

/** Saved or followed stories that the edition no longer holds. Only their
 * dates are known, so each entry has a number to tell the buttons apart. */
export function AbsentStories({ kind, rows, lang, remove }: {
  kind: "saved" | "following";
  rows: { id: string; date?: string; version?: number; children?: ReactNode }[];
  lang: Language;
  remove: (ids: string[]) => void;
}) {
  const panel = useRef<HTMLDetailsElement>(null);
  if (!rows.length) return null;
  const t = (key: keyof typeof copy) => copy[key][{ it: 0, en: 1, es: 2, fr: 3, de: 4 }[lang]];
  const action = t(kind === "saved" ? "remove" : "unfollow");
  function drop(ids: string[]) {
    remove(ids);
    if (ids.length === rows.length) focusRegion("collection-title");
    else panel.current?.querySelector("summary")?.focus();
  }
  return <details ref={panel} className="brief-note absent-stories">
    <summary>{t(kind)} · {rows.length}</summary>
    <small>{t(kind === "saved" ? "savedNote" : "followingNote")}</small>
    <ol>{rows.map(({ id, date, version, children }, i) => {
      const day = date && dateLabel(date, lang);
      const label = [day ? (kind === "saved" ? day : t("lastRead") + " " + day) : t("unknown"),
        version !== undefined && "#" + version].filter(Boolean).join(" · ");
      return <li key={id}>
        <span>{label}</span>
        <button type="button" aria-label={[action, i + 1, label].join(" · ")} onClick={() => drop([id])}>{action}</button>
        {children}
      </li>;
    })}</ol>
    {rows.length > 1 && <button type="button" onClick={() => {
      if (window.confirm(t("confirm"))) drop(rows.map(row => row.id));
    }}>{t(kind === "saved" ? "removeAll" : "unfollowAll")}</button>}
  </details>;
}
