import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Check, Palette, X } from "lucide-react";
import palettes from "./palettes.json";
import type { Language } from "./data";
import {
  type Appearance,
  applyAppearance,
  aegeanPair,
  choices,
  colors,
  defaults,
  parseAppearance,
  storageKey,
} from "./appearance";
import "./appearance.css";

const words = {
  title: ["Aspetto", "Apariencia", "Appearance", "Apparence", "Darstellung"],
  day: [
    "Tema diurno",
    "Tema diurno",
    "Day palette",
    "Palette de jour",
    "Tagesfarben",
  ],
  night: [
    "Tema notturno",
    "Tema nocturno",
    "Night palette",
    "Palette de nuit",
    "Nachtfarben",
  ],
  pair: [
    "Usa Aegean giorno e notte",
    "Usar Aegean de día y de noche",
    "Use Aegean day and night",
    "Utiliser Aegean jour et nuit",
    "Aegean für Tag und Nacht verwenden",
  ],
  active: ["In uso", "En uso", "Active", "En cours", "Aktiv"],
  mode: ["Modalità", "Modo", "Mode", "Mode", "Modus"],
  system: ["Sistema", "Sistema", "System", "Système", "System"],
  light: ["Chiara", "Claro", "Light", "Clair", "Hell"],
  dark: ["Scura", "Oscuro", "Dark", "Sombre", "Dunkel"],
  oled: ["OLED", "OLED", "OLED", "OLED", "OLED"],
  typeface: ["Carattere", "Tipografía", "Typeface", "Police", "Schriftart"],
  editorial: [
    "Editoriale",
    "Editorial",
    "Editorial",
    "Éditoriale",
    "Zeitungsschrift",
  ],
  sans: [
    "Lineare",
    "Sin remates",
    "Sans serif",
    "Sans empattement",
    "Serifenlos",
  ],
  scale: [
    "Dimensione testo",
    "Tamaño del texto",
    "Text size",
    "Taille du texte",
    "Textgröße",
  ],
  small: ["Piccolo", "Pequeño", "Small", "Petit", "Klein"],
  normal: ["Normale", "Normal", "Medium", "Moyen", "Mittel"],
  large: ["Grande", "Grande", "Large", "Grand", "Groß"],
  measure: [
    "Colonna di lettura",
    "Columna de lectura",
    "Reading width",
    "Largeur de lecture",
    "Lesebreite",
  ],
  narrow: ["Stretta", "Estrecha", "Narrow", "Étroite", "Schmal"],
  regular: ["Media", "Media", "Medium", "Moyenne", "Mittel"],
  wide: ["Ampia", "Ancha", "Wide", "Large", "Breit"],
  density: [
    "Elenco notizie",
    "Lista de noticias",
    "Story list",
    "Liste des articles",
    "Artikelliste",
  ],
  relaxed: ["Arioso", "Espaciosa", "Comfortable", "Aérée", "Locker"],
  compact: ["Compatto", "Compacta", "Compact", "Compacte", "Kompakt"],
  close: ["Chiudi", "Cerrar", "Close", "Fermer", "Schließen"],
  done: ["Fine", "Listo", "Done", "Terminé", "Fertig"],
  reset: [
    "Ripristina",
    "Restablecer",
    "Reset",
    "Réinitialiser",
    "Zurücksetzen",
  ],
  preview: [
    "Una storia, più prospettive.",
    "Una noticia, muchas perspectivas.",
    "One story, many perspectives.",
    "Une histoire, plusieurs points de vue.",
    "Eine Geschichte, viele Perspektiven.",
  ],
  device: [
    "Solo su questo dispositivo",
    "Solo en este dispositivo",
    "On this device only",
    "Sur cet appareil uniquement",
    "Nur auf diesem Gerät",
  ],
} as const;
const systemMode = "(prefers-color-scheme: dark)";

function load() {
  try {
    return parseAppearance(localStorage.getItem(storageKey));
  } catch {
    return defaults;
  }
}

export function AppearanceControl({ lang }: { lang: Language }) {
  const t = (id: keyof typeof words) =>
    words[id][{ it: 0, es: 1, en: 2, fr: 3, de: 4 }[lang]];
  const [theme, setTheme] = useState(load);
  const [dark, setDark] = useState(() => window.matchMedia(systemMode).matches);
  const [open, setOpen] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);

  useLayoutEffect(() => applyAppearance(document, theme, dark), [theme, dark]);
  useLayoutEffect(() => {
    if (open) dialog.current?.showModal();
  }, [open]);
  useEffect(() => {
    const media = window.matchMedia(systemMode);
    const changed = () => setDark(media.matches);
    const sync = (event: StorageEvent) => {
      if (event.key === storageKey || event.key === null) setTheme(load());
    };
    media.addEventListener("change", changed);
    window.addEventListener("storage", sync);
    return () => {
      media.removeEventListener("change", changed);
      window.removeEventListener("storage", sync);
    };
  }, []);
  function update(value: Appearance) {
    setTheme(value);
    try {
      localStorage.setItem(storageKey, JSON.stringify(value));
    } catch {
      /* Continue with the live choice. */
    }
  }

  const active = colors(theme, dark).scheme === "dark" ? "night" : "day";
  return (
    <>
      <button
        type="button"
        className="appearance-open"
        title={t("title")}
        aria-label={t("title")}
        aria-haspopup="dialog"
        onClick={() => setOpen(true)}
      >
        <Palette size={18} />
      </button>
      {open &&
        createPortal(
          <dialog
            ref={dialog}
            className="appearance-dialog"
            aria-label={t("title")}
            onClose={() => setOpen(false)}
          >
            <div className="line">
              <h2>{t("title")}</h2>
              <button
                type="button"
                aria-label={t("close")}
                onClick={() => dialog.current?.close()}
              >
                <X size={20} />
              </button>
            </div>
            <small>{t("device")}</small>
            {(Object.keys(choices) as (keyof Appearance)[]).map((field) => (
              <fieldset key={field}>
                <legend>
                  {t(field)}
                  {field === active && <small>{t("active")}</small>}
                </legend>
                <div className={"appearance-options option-" + field}>
                  {choices[field].map((value) => {
                    const palette =
                      field === "day" || field === "night"
                        ? (value as keyof typeof palettes)
                        : null;
                    const sample = palette && palettes[palette];
                    const label = palette
                      ? palette.startsWith("aegean-")
                        ? "Aegean"
                        : palette[0].toUpperCase() + palette.slice(1)
                      : t(value as keyof typeof words);
                    return (
                      <label key={value} data-selected={theme[field] === value}>
                        <input
                          type="radio"
                          name={field}
                          value={value}
                          checked={theme[field] === value}
                          onChange={() => update({ ...theme, [field]: value })}
                        />
                        {sample && (
                          <span
                            className="palette-sample"
                            aria-hidden
                            style={{
                              backgroundColor: sample.paper,
                              borderBottomColor: sample["secondary-accent"],
                              color: sample.ink,
                            }}
                          >
                            Aa
                            <span
                              style={{
                                backgroundColor: sample.accent,
                                color: sample["on-accent"],
                              }}
                            >
                              {theme[field] === value && (
                                <Check size={14} strokeWidth={3} />
                              )}
                            </span>
                          </span>
                        )}
                        {label}
                      </label>
                    );
                  })}
                </div>
                {field === "night" && (
                  <button
                    type="button"
                    className="appearance-pair"
                    onClick={() => update(aegeanPair(theme))}
                    disabled={
                      theme.mode === "system" &&
                      theme.day === "aegean-light" &&
                      theme.night === "aegean-dark"
                    }
                  >
                    {t("pair")}
                  </button>
                )}
                {field === "scale" && (
                  <div className="appearance-preview">{t("preview")}</div>
                )}
              </fieldset>
            ))}
            <div className="line">
              <button type="button" onClick={() => update(defaults)}>
                {t("reset")}
              </button>
              <button
                type="button"
                className="primary"
                onClick={() => dialog.current?.close()}
              >
                {t("done")}
              </button>
            </div>
          </dialog>,
          document.body,
        )}
    </>
  );
}
