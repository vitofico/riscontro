export const readingCopy = {
  "it": {
    "sourceReading": "Dalle fonti",
    "translatedItem": "Traduzione automatica",
    "headline": "Solo titolo",
    "unverified": "Non ho potuto verificare il testo IA. La richiesta è stata conteggiata.",
    "explore": "Approfondisci",
    "reset": "Nuova conversazione",
    "memory": "Per dare contesto inviamo all’IA gli ultimi tre scambi abbreviati.",
    "impact": "Quali conseguenze sono documentate?",
    "gaps": "Quali punti restano da chiarire?",
    "explain": "Puoi spiegare meglio questo passaggio?",
    "noWeb": "Nessuna fonte web utilizzabile. Risposta basata sulle fonti disponibili.",
    "forgetStyle": "Azzera stile e durata",
  },
  "en": {
    "sourceReading": "From the sources",
    "translatedItem": "Translated",
    "headline": "Headline only",
    "unverified": "I couldn’t verify the AI text. This request counted toward your limit.",
    "explore": "Explore further",
    "reset": "New conversation",
    "memory": "We send the last three shortened exchanges to AI for context.",
    "impact": "Which consequences are documented?",
    "gaps": "What remains unclear?",
    "explain": "Can you explain this passage in more detail?",
    "noWeb": "No usable web results. Only existing reports were used.",
    "forgetStyle": "Reset style and length",
  },
  "es": {
    "sourceReading": "De las fuentes",
    "translatedItem": "Traducción automática",
    "headline": "Solo titular",
    "unverified": "No he podido verificar el texto de la IA. La solicitud se ha contabilizado.",
    "explore": "Profundiza",
    "reset": "Nueva conversación",
    "memory": "Enviamos a la IA los tres últimos intercambios abreviados como contexto.",
    "impact": "¿Qué consecuencias están documentadas?",
    "gaps": "¿Qué queda por aclarar?",
    "explain": "¿Puedes explicar mejor este pasaje?",
    "noWeb": "Sin resultados web utilizables. Solo se usaron las fuentes disponibles.",
    "forgetStyle": "Restablecer estilo y duración",
  },
  "fr": {
    "sourceReading": "Dans les sources",
    "translatedItem": "Traduction automatique",
    "headline": "Titre seul",
    "unverified": "Je n’ai pas pu vérifier le texte de l’IA. La demande a été comptabilisée.",
    "explore": "Approfondir",
    "reset": "Nouvelle conversation",
    "memory": "Les trois derniers échanges abrégés sont transmis à l’IA pour le contexte.",
    "impact": "Quelles conséquences sont documentées ?",
    "gaps": "Que reste-t-il à éclaircir ?",
    "explain": "Peux-tu détailler ce passage ?",
    "noWeb": "Aucun résultat web utilisable. Seules les sources disponibles ont été utilisées.",
    "forgetStyle": "Réinitialiser style et durée",
  },
  "de": {
    "sourceReading": "Aus den Quellen",
    "translatedItem": "Automatisch übersetzt",
    "headline": "Nur Überschrift",
    "unverified": "Ich konnte den KI-Text nicht überprüfen. Die Anfrage wurde mitgezählt.",
    "explore": "Vertiefen",
    "reset": "Neues Gespräch",
    "memory": "Die letzten drei gekürzten Beiträge mit Antworten gehen als Kontext an die KI.",
    "impact": "Welche Folgen sind belegt?",
    "gaps": "Was bleibt offen?",
    "explain": "Kannst du diese Passage näher erklären?",
    "noWeb": "Keine passenden Webtreffer. Nur vorhandene Berichte wurden verwendet.",
    "forgetStyle": "Stil und Dauer zurücksetzen",
  }
};

const styles = ["news","plain","technical","narrative","brief","analysis"] as const;
export const durations = {flash:"30 s", short:"2 min", medium:"5 min", long:"10 min"};
export type ReadingTurn = import("./data").ReadingDetails & { receipt?:string; article?: boolean; source_reading?: import("./data").ReadingItem[]; reading_fallback?: boolean; background?: import("./data").Article[]; question: string; claims: import("./data").Claim[] };
export function historyFor(turns: ReadingTurn[]) {
  return turns.filter(turn => !turn.reading_fallback).slice(-3).map(({question, claims}) => ({
    question: [...question.trim()].slice(0,200).join(""),
    answer: [...claims.map(c => c.text).join(" ")].slice(0,440).join(""),
  }));
}

type Choice = {style: typeof styles[number]; depth: keyof typeof durations};
export const styleKey = (id?: string) => "riscontro.style.1." + (id ?? "guest");
function choices(key: string): Map<string, Choice[]> {
  try {
    const data = JSON.parse(localStorage.getItem(key) ?? "[]");
    return new Map(data.filter(([topic, rows]: [string,Choice[]]) =>
      typeof topic === "string" && Array.isArray(rows) && rows.length <= 5 &&
      rows.every(c => styles.includes(c.style) && Object.hasOwn(durations, c.depth))
    ).slice(-64));
  } catch { return new Map(); }
}
export function favorite(rows: Choice[]) {
  if (!rows.length) return;
  const recent = [...rows].reverse();
  function mode<T>(values: T[]) {
    const count = (v:T) => values.filter(x => x === v).length;
    return values.reduce((best,v) => count(v) > count(best) ? v : best);
  }
  return {style: mode(recent.map(c => c.style)), depth: mode(recent.map(c => c.depth))};
}
export function learnedChoice(key:string, topic:string) {
  return favorite(choices(key).get(topic) ?? []);
}
export function rememberChoice(key:string, topic:string, choice?:Choice) {
  if (!topic) return;
  const map = choices(key);
  const recent = map.get(topic) ?? [];
  map.delete(topic);
  if (choice) map.set(topic, [...recent, choice].slice(-5));
  try { localStorage.setItem(key, JSON.stringify([...map].slice(-64))); } catch { /* Storage unavailable */ }
}

export const speedCopy = {
  it: { update: "Leggi la versione con più fonti", quick: "Una sola ricerca, senza secondo fornitore. Potrebbero mancare riscontri.", prepare: "Prepara il primo approfondimento", cost: "Lettura standard con ricerca web. Usa una richiesta del budget automatico." },
  en: { update: "Read the version with more sources", quick: "One search, no second provider. Coverage may be limited.", prepare: "Prepare the top story", cost: "Standard reading with web search. Uses one request from the automatic allowance." },
  es: { update: "Leer la versión con más fuentes", quick: "Una búsqueda, sin segundo proveedor. La cobertura puede ser limitada.", prepare: "Preparar la primera noticia", cost: "Lectura estándar con búsqueda web. Usa una solicitud del presupuesto automático." },
  fr: { update: "Lire la version avec plus de sources", quick: "Une recherche sans second fournisseur. La couverture peut être limitée.", prepare: "Préparer le premier article", cost: "Lecture standard avec recherche web. Utilise une requête du budget automatique." },
  de: { update: "Fassung mit mehr Quellen lesen", quick: "Eine Suche ohne zweiten Anbieter. Die Quellenlage kann begrenzt sein.", prepare: "Ersten Artikel vorbereiten", cost: "Standardartikel mit Websuche. Verbraucht eine Anfrage aus dem automatischen Budget." },
};

export type ReadingReply = Omit<ReadingTurn, "question"> & { version: number; budget: import("./data").Budget };
type Preview = {retrying: boolean; article?: ReadingReply};

// A progress response can race navigation or the final answer. Never put it in history.
export async function pollPreview(api: import("./session").Requester, id: string, version: number,
  current: () => boolean, show: (article?: ReadingReply) => void) {
  while (current()) {
    await new Promise(resolve => setTimeout(resolve, 1500));
    if (!current()) return;
    try {
      const result = await api<Preview>("reading-preview/" + id);
      if (!current()) return;
      if (result.retrying) {
        const a = result.article;
        show(a?.version === version && a.coverage === "single" && a.claims.length ? a : undefined);
        return;
      }
    } catch { return; } // Progress is optional, including on older servers.
  }
}
