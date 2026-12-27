import { useImperativeHandle, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Check, Palette, X } from "lucide-react";
import palettes from "./palettes.json";
import { settingsText } from "./settingsCopy";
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
  edit,
  matchedStyle,
  resetColors,
  sameLook,
  session,
  styleNames,
  styles,
  typography,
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
  contrast:["Contrasto","Contraste","Contrast","Contraste","Kontrast"],
  high:["Alto","Alto","High","Élevé","Hoch"],
  standard:["Normale","Normal","Standard","Standard","Standard"],
  spacing:["Spazio tra paragrafi","Espacio entre párrafos","Paragraph spacing","Espacement des paragraphes","Absatzabstand"],
  spaced:["Ampio","Amplio","Wide","Large","Weit"],
  targets:["Area di tocco","Área táctil","Touch targets","Zones tactiles","Berührungsflächen"],
  generous:["Grande","Grande","Larger","Grandes","Größer"],
  device:["Di sistema","Del sistema","Device font","Police système","Systemschrift"],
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
  presets: ["Stili di lettura", "Estilos de lectura", "Reading styles", "Styles de lecture", "Lesestile"],
  scan: ["Lettura rapida", "Vista rápida", "Quick scan", "Lecture rapide", "Überblick"],
  longRead: ["Lettura distesa", "Lectura pausada", "Long read", "Lecture longue", "Langes Lesen"],
  largePrint: ["Testo grande", "Letra grande", "Large print", "Grands caractères", "Großdruck"],
  custom: ["Personalizzato", "Personalizado", "Custom", "Personnalisé", "Individuell"],
  resetType: ["Ripristina testo e spaziatura", "Restaurar texto y espaciado", "Reset text and spacing", "Réinitialiser le texte et les espacements", "Text und Abstände zurücksetzen"],
  resetColors: ["Ripristina colori", "Restaurar colores", "Reset colors", "Réinitialiser les couleurs", "Farben zurücksetzen"],
  undo: ["Annulla", "Deshacer", "Undo", "Annuler", "Rückgängig"],
  redo: ["Ripeti", "Rehacer", "Redo", "Rétablir", "Wiederholen"],
  revert: ["Annulla le modifiche", "Revertir cambios", "Revert changes", "Annuler les modifications", "Änderungen verwerfen"],
  sample: ["Anteprima", "Vista previa", "Preview", "Aperçu", "Vorschau"],
  opposite: ["Inverti giorno e notte", "Alternar día y noche", "Swap day and night", "Inverser le jour et la nuit", "Tag und Nacht tauschen"],
  before: ["Prima delle modifiche", "Antes de los cambios", "Before edits", "Avant modification", "Vor Änderungen"],
  headline: ["Riapre la biblioteca sul fiume", "Reabre la biblioteca junto al río", "Riverside library reopens", "La bibliothèque du quai rouvre", "Bibliothek am Fluss öffnet wieder"],
  meta: ["Cultura · 2 min", "Cultura · 2 min", "Culture · 2 min", "Culture · 2 min", "Kultur · 2 Min."],
  paragraph: ["Dalle nuove sale di lettura al primo piano si vedono il ponte e i giardini sulla riva opposta.", "Las nuevas salas de lectura de la primera planta dan al puente y a los jardines de la otra orilla.", "The new reading rooms on the first floor overlook the bridge and the gardens on the opposite bank.", "Les nouvelles salles de lecture du premier étage donnent sur le pont et les jardins de l’autre rive.", "Von den neuen Lesesälen im ersten Stock aus sieht man die Brücke und die Gärten am anderen Ufer."],
  deviceNotice: [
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

export function AppearanceControl({ lang, openRef }: { lang: Language; openRef?: React.Ref<() => void> }) {
  const t = (id: keyof typeof words) =>
    words[id][{ it: 0, es: 1, en: 2, fr: 3, de: 4 }[lang]];
  const [history, setHistory] = useState(() => session(load()));
  const { current: theme, start } = history;
  const [before, setBefore] = useState(false);
  const [opposite, setOpposite] = useState(false);
  const [dark, setDark] = useState(() => window.matchMedia(systemMode).matches);
  const [open, setOpen] = useState(false);
  const [sessionOnly, temporary] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);

  useLayoutEffect(() => applyAppearance(document, theme, dark), [theme, dark]);
  useLayoutEffect(() => {
    if (open) dialog.current?.showModal();
  }, [open]);
  useEffect(() => {
    const media = window.matchMedia(systemMode);
    const changed = () => setDark(media.matches);
    const sync = (event: StorageEvent) => {
      if (event.key === storageKey || event.key === null) {
        setHistory(session(load()));
        temporary(false);
        setBefore(false);
        setOpposite(false);
      }
    };
    media.addEventListener("change", changed);
    window.addEventListener("storage", sync);
    return () => {
      media.removeEventListener("change", changed);
      window.removeEventListener("storage", sync);
    };
  }, []);
  function update(value: Appearance | "undo" | "redo") {
    const next = edit(history, value);
    setHistory(next);
    setBefore(false);
    setOpposite(false);
    try {
      localStorage.setItem(storageKey, JSON.stringify(next.current));
      temporary(false);
    } catch {
      temporary(true);
    }
  }

  function showPanel() {
    setHistory(session(theme));
    setOpposite(false);
    setBefore(false);
    setOpen(true);
  }
  useImperativeHandle(openRef, () => showPanel);
  const resolved = colors(theme, dark);
  const active = resolved.scheme === "dark" ? "night" : "day";
  const sample = before ? start : theme;
  const flipped = colors(sample, dark).scheme === "dark" ? "light" : "dark";
  const preview: Appearance = opposite ? { ...sample, mode: flipped } : sample;
  const paper = colors(preview, dark);
  const preset = matchedStyle(theme);
  const changed = !sameLook(start, theme);
  const originalColors = resetColors(theme);
  const originalText = { ...theme, ...typography(defaults),spacing:defaults.spacing,targets:defaults.targets };
  const paletteName = (id: string) =>
    id.startsWith("aegean-") ? "Aegean" : id[0].toUpperCase() + id.slice(1);
  return (
    <>
      <button
        type="button"
        className="appearance-open"
        title={t("title")}
        aria-label={t("title")}
        aria-haspopup="dialog"
        onClick={showPanel}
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
            <small>{t("deviceNotice")}</small>
            {sessionOnly && <small role="status">{settingsText(lang)("sessionOnly")}</small>}
            <fieldset>
              <legend>{t("presets")} <small>{t(preset ?? "custom")}</small></legend>
              <div className="look-actions look-presets">
                {styleNames.map(name => (
                  <button type="button" key={name} aria-pressed={preset === name}
                    onClick={() => update({ ...theme, ...styles[name] })}>
                    {t(name)}
                  </button>
                ))}
              </div>
            </fieldset>
            <div className="look-current" role="status">
              {t("active")} · {paletteName(resolved.palette)} · {t(theme.mode === "oled" ? "oled" : resolved.scheme)}
            </div>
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
                      ? paletteName(palette)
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
                {field === "night" && (
                  <button className="look-reset" type="button"
                    disabled={sameLook(theme, originalColors)}
                    onClick={() => update(originalColors)}>{t("resetColors")}</button>
                )}
              </fieldset>
            ))}
            <button type="button" className="look-reset"
              disabled={sameLook(theme, originalText)}
              onClick={() => update(originalText)}>{t("resetType")}</button>
            <fieldset>
              <legend>{t("sample")}</legend>
              <div className="look-actions look-compare">
                <button type="button" aria-pressed={opposite}
                  onClick={() => setOpposite(!opposite)}>{t("opposite")}</button>
                <button type="button" aria-pressed={before} disabled={!changed}
                  onClick={() => setBefore(!before)}>{t("before")}</button>
              </div>
              <div className="appearance-preview" data-palette={paper.palette}
                style={{
                  color: paper.ink, backgroundColor: paper.paper,
                  borderColor: paper.rule, borderLeftColor: paper.accent,
                  fontFamily: preview.typeface==="device"?"system-ui":preview.typeface === "sans" ? "var(--body-face)" : "var(--serif)",
                  fontSize: { small: 16, normal: 17, large: 20 }[preview.scale],
                  paddingBlock: preview.density === "compact" ? 9 : 16,
                }}>
                <div style={{ width: { narrow: "80%", regular: "92%", wide: "100%" }[preview.measure] }}>
                  <small style={{ color: paper.accent }}>{t("meta")}</small>
                  <strong>{t("headline")}</strong>
                  {t("paragraph")}
                  <details style={{marginBlockStart:preview.spacing==="spaced"?"2em":".6em"}}>
                    <summary>IT · ES · EN · FR · DE</summary>
                    <p lang="it">La città riapre il ponte sui binari</p>
                    <p lang="es">Mañana vuelven los trenes regionales</p>
                    <p lang="en">Night trains return to the coast</p>
                    <p lang="fr">Le réseau s’étend jusqu’à la frontière</p>
                    <p lang="de">Neue Fahrpläne für den Fernverkehr</p>
                  </details>
                  <small style={{ color: paper["ink-2"] }}>
                    {paletteName(paper.palette)} · {t(preview.mode === "oled" ? "oled" : paper.scheme)}
                  </small>
                </div>
              </div>
            </fieldset>
            <div className="look-actions look-history">
              <button type="button" disabled={!history.past.length} onClick={() => update("undo")}>{t("undo")}</button>
              <button type="button" disabled={!history.future.length} onClick={() => update("redo")}>{t("redo")}</button>
              <button type="button" disabled={!changed} onClick={() => update(start)}>{t("revert")}</button>
            </div>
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
