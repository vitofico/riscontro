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
  title: ["Aspetto", "Apariencia", "Appearance"],
  day: ["Tema diurno", "Tema diurno", "Day palette"],
  night: ["Tema notturno", "Tema nocturno", "Night palette"],
  pair: [
    "Usa Aegean giorno e notte",
    "Usar Aegean de día y de noche",
    "Use Aegean day and night",
  ],
  active: ["In uso", "En uso", "Active"],
  mode: ["Modalità", "Modo", "Mode"],
  system: ["Sistema", "Sistema", "System"],
  light: ["Chiara", "Claro", "Light"],
  dark: ["Scura", "Oscuro", "Dark"],
  oled: ["OLED", "OLED", "OLED"],
  typeface: ["Carattere", "Tipografía", "Typeface"],
  editorial: ["Editoriale", "Editorial", "Editorial"],
  sans: ["Lineare", "Sin remates", "Sans serif"],
  scale: ["Dimensione testo", "Tamaño del texto", "Text size"],
  small: ["Piccolo", "Pequeño", "Small"],
  normal: ["Normale", "Normal", "Medium"],
  large: ["Grande", "Grande", "Large"],
  measure: ["Colonna di lettura", "Columna de lectura", "Reading width"],
  narrow: ["Stretta", "Estrecha", "Narrow"],
  regular: ["Media", "Media", "Medium"],
  wide: ["Ampia", "Ancha", "Wide"],
  density: ["Elenco notizie", "Lista de noticias", "Story list"],
  relaxed: ["Arioso", "Espaciosa", "Comfortable"],
  compact: ["Compatto", "Compacta", "Compact"],
  close: ["Chiudi", "Cerrar", "Close"],
  done: ["Fine", "Listo", "Done"],
  reset: ["Ripristina", "Restablecer", "Reset"],
  preview: [
    "Una storia, più prospettive.",
    "Una noticia, muchas perspectivas.",
    "One story, many perspectives.",
  ],
  device: [
    "Solo su questo dispositivo",
    "Solo en este dispositivo",
    "On this device only",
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
    words[id][lang === "it" ? 0 : lang === "es" ? 1 : 2];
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
