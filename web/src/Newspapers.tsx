import type { Language } from "./data";
import { readerCopy } from "./readerCopy";
import { useState } from "react";

const papers = {
  it: [
    ["Corriere della Sera", "www.corriere.it"],
    ["la Repubblica", "www.repubblica.it"],
  ],
  es: [
    ["EL PAÍS", "elpais.com"],
    ["El Mundo", "www.elmundo.es"],
  ],
  en: [
    ["The Guardian", "www.theguardian.com"],
    ["The Independent", "www.independent.co.uk"],
  ],
  de: [
    ["Süddeutsche Zeitung", "www.sueddeutsche.de"],
    ["FAZ", "www.faz.net"],
  ],
  fr: [
    ["Le Monde", "www.lemonde.fr"],
    ["Le Figaro", "www.lefigaro.fr"],
  ],
} as const;

export function Newspapers({ lang, title }: { lang: Language; title: string }) {
  const t = readerCopy(lang);
  const [copied, setCopied] = useState(false);
  return (
    <details className="other-papers">
      <summary>{t("papers")}</summary>
      <p>{t("externalPapers")}</p>
      <button
        className="prep"
        onClick={async () => {
          try {
            await navigator.clipboard.writeText(title);
            setCopied(true);
          } catch {
            window.prompt(t("copyHeadline"), title);
          }
        }}
      >
        <span aria-live="polite">
          {t(copied ? "headlineCopied" : "copyHeadline")}
        </span>
      </button>
      {papers[lang].map(([name, host]) => (
        <a
          key={host}
          href={"https://" + host + "/"}
          target="_blank"
          rel="noopener noreferrer"
        >
          {name} ↗
        </a>
      ))}
    </details>
  );
}
