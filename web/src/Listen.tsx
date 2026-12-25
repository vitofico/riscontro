import { useEffect, useMemo, useRef, useState } from "react";
import {
  Headphones,
  ChevronLeft,
  ChevronRight,
  Pause,
  Play,
  Square,
  SkipForward,
  SkipBack,
} from "lucide-react";
import type { Language, Story } from "./data";
import { translate } from "./i18n";
import { readerCopy } from "./readerCopy";
import {
  narration, narrationSeconds, remainingSeconds, duration, chosenVoices, voiceGroups,
} from "./speech";
import "./listen.css";

const controls = {
  it: ["Voce locale", "Passaggio precedente", "Passaggio successivo", "Tempo rimasto", "Seleziona un passaggio per ascoltare da lì."],
  en: ["Local voice", "Previous passage", "Next passage", "Time left", "Select a passage to listen from there."],
  es: ["Voz local", "Pasaje anterior", "Pasaje siguiente", "Tiempo restante", "Selecciona un pasaje para escuchar desde ahí."],
  fr: ["Voix locale", "Passage précédent", "Passage suivant", "Temps restant", "Sélectionnez un passage pour commencer l’écoute à cet endroit."],
  de: ["Lokale Stimme", "Vorheriger Abschnitt", "Nächster Abschnitt", "Verbleibende Zeit", "Wähle einen Abschnitt, um dort mit dem Hören zu beginnen."],
};

export function Listen({
  stories,
  lang,
}: {
  stories: Story[];
  lang: Language;
}) {
  const t = translate(lang),
    r = readerCopy(lang);
  const [voiceLabel, previous, next, remaining, hint] = controls[lang];
  const [voices, updateVoices] = useState<SpeechSynthesisVoice[]>([]);
  const [waiting, wait] = useState(true);
  const [single, only] = useState(false);
  const [extended, extend] = useState(false);
  const [quiet, silence] = useState(false);
  const [stopAfter, setStopAfter] = useState(false);
  const [rate, setRate] = useState(1);
  const [index, show] = useState(-1);
  const [part, select] = useState(0);
  const [paused, pause] = useState(false);
  const [error, fail] = useState(false);
  const generation = useRef(0);
  const timer = useRef<number>(undefined);
  const active = useRef<SpeechSynthesisUtterance | null>(null);
  const synth = window.speechSynthesis;
  const supported = !!synth && !!window.SpeechSynthesisUtterance;
  const [preferences, prefer] = useState<Record<string, string>>({});
  const groups = useMemo(() => voiceGroups(voices), [voices]);
  const selected = useMemo(() => chosenVoices(groups, preferences), [groups, preferences]);
  const items = useMemo(
    () => narration(stories, lang, selected, single, extended),
    [stories, lang, selected, single, extended],
  );
  const content = useMemo(
    () => JSON.stringify(items.map((i) => [i.id, i.text, i.voice.voiceURI])),
    [items],
  );
  const skipped = stories.filter(
    (story) => !items.some((item) => item.id === story.id),
  );
  const current = items[index];
  function cancel() {
    generation.current++;
    window.clearTimeout(timer.current);
    if (active.current) {
      active.current = null;
      synth.cancel();
    }
  }
  function stop() {
    cancel();
    show(-1);
    select(0);
    pause(false);
    fail(false);
  }
  useEffect(() => {
    if (!supported) return;
    const refresh = () => {
      const next = synth.getVoices();
      if (next.length) wait(false);
      updateVoices(next);
    };
    refresh();
    const timeout = window.setTimeout(() => {
      refresh();
      wait(false);
    }, 1800);
    synth.addEventListener("voiceschanged", refresh);
    window.addEventListener("pagehide", stop);
    return () => {
      window.clearTimeout(timeout);
      synth.removeEventListener("voiceschanged", refresh);
      window.removeEventListener("pagehide", stop);
    };
  }, [synth, supported]);
  useEffect(() => {
    show(-1);
    pause(false);
    fail(false);
    return cancel;
  }, [content]);
  function play(position: number, passage = 0, hold = false) {
    stop();
    const item = items[position];
    if (!item || !item.voice.localService || !item.chunks[passage]) return;
    show(position);
    select(passage);
    if (hold) {
      pause(true);
      return;
    }
    const id = generation.current;
    function failed() {
      if (id !== generation.current) return;
      cancel();
      pause(true);
      fail(true);
    }
    try {
      const utterance = new SpeechSynthesisUtterance(item.chunks[passage]);
      utterance.voice = item.voice;
      utterance.rate = rate;
      utterance.lang = item.voice.lang;
      utterance.onend = () => {
        if (id !== generation.current) return;
        window.clearTimeout(timer.current);
        active.current = null;
        if (passage + 1 < item.chunks.length) play(position, passage + 1);
        else if (stopAfter) stop();
        else play(position + 1);
      };
      utterance.onerror = failed;
      utterance.onstart = () => {
        if (id !== generation.current) return;
        window.clearTimeout(timer.current);
        timer.current = window.setTimeout(
          failed,
          Math.max(30000, (item.chunks[passage].length * 400) / rate),
        );
      };
      active.current = utterance;
      timer.current = window.setTimeout(failed, 15000);
      synth.speak(utterance);
    } catch {
      failed();
    }
  }
  if (!stories.length) return null;
  if (!supported) return <small className="listen-note">{r("noSpeech")}</small>;
  if (!items.length && !single)
    return (
      <small className="listen-note">
        {waiting ? t("loading") : t("voiceUnavailable")}
      </small>
    );
  return (
    <div className="listen">
      <button
        disabled={!items.length}
        onClick={() => {
          if (!current) play(0);
          else if (paused) play(index, part);
          else {
            cancel();
            pause(true);
          }
        }}
      >
        {!current ? (
          <Headphones size={17} />
        ) : paused ? (
          <Play size={16} />
        ) : (
          <Pause size={16} />
        )}
        {!current ? t("listen") : paused ? r("restart") : t("pauseAudio")}
      </button>
      {current && (
        <>
          <span aria-live={quiet ? "off" : "polite"}>
            {index + 1} / {items.length} ·{" "}
            <span lang={current.titleLang}>{current.title}</span>
          </span>
          <button
            aria-label={t("previousStory")}
            title={t("previousStory")}
            disabled={index <= 0}
            onClick={() => play(index - 1, 0, paused && !error)}
          >
            <SkipBack size={15} />
          </button>
          <div className="passage-controls">
            <button
              aria-label={previous}
              title={previous}
              disabled={part === 0}
              onClick={() => play(index, part - 1, paused)}
            >
              <ChevronLeft size={16} />
            </button>
            <small>{part + 1} / {current.chunks.length}</small>
            <button
              aria-label={next}
              title={next}
              disabled={part + 1 >= current.chunks.length}
              onClick={() => play(index, part + 1, paused)}
            >
              <ChevronRight size={16} />
            </button>
          </div>
          <button
            aria-label={t("nextAudio")}
            title={t("nextAudio")}
            disabled={index >= items.length - 1}
            onClick={() => play(index + 1, 0, paused && !error)}
          >
            <SkipForward size={15} />
          </button>
          <button onClick={stop}>
            <Square size={15} />
            {t("stopAudio")}
          </button>
        </>
      )}
      <select
        aria-label={t("listenRate")}
        disabled={!!current}
        value={rate}
        onChange={(e) => setRate(Number(e.target.value))}
      >
        {[0.75, 1, 1.25, 1.5, 2].map((n) => (
          <option key={n} value={n}>
            {n}×
          </option>
        ))}
      </select>
      <small>
        {current ? remaining : t("audioLength")} · ≈{" "}
        {duration(current
          ? remainingSeconds(items, index, part, rate, stopAfter)
          : narrationSeconds(items, rate))}
      </small>
      {error ? (
        <small role="alert">{t("voiceError")}</small>
      ) : (
        <small>
          {t("localAudio")} · {items.length}/{stories.length}
        </small>
      )}
      <details>
        <summary>
          {r("transcript")} · {r("exclude")} {skipped.length}
        </summary>
        <label>
          <input
            type="checkbox"
            checked={quiet}
            onChange={(e) => silence(e.target.checked)}
          />
          {r("quiet")}
        </label>
        <label>
          <input
            type="checkbox"
            disabled={!!current}
            checked={stopAfter}
            onChange={(e) => setStopAfter(e.target.checked)}
          />
          {r("stopAfter")}
        </label>
        <label>
          <input
            type="checkbox"
            disabled={!!current}
            checked={single}
            onChange={(e) => only(e.target.checked)}
          />
          {r("single")} · {lang.toUpperCase()}
        </label>
        <label>
          <input
            type="checkbox"
            disabled={!!current}
            checked={extended}
            onChange={(e) => extend(e.target.checked)}
          />
          {r("extended")}
        </label>
        {[...groups].map(([key, group]) => {
          const item = items.find((item) => group.includes(item.voice));
          if (group.length < 2 || !item) return null;
          return (
            <label key={key} className="voice-choice">
              {voiceLabel} · {key.toUpperCase()}
              <select
                disabled={!!current}
                value={item.voice.voiceURI}
                onChange={(e) => prefer({ ...preferences, [key]: e.target.value })}
              >
                {group.map((voice) => (
                  <option key={voice.voiceURI} value={voice.voiceURI}>
                    {voice.name} ({voice.lang})
                  </option>
                ))}
              </select>
            </label>
          );
        })}
        <ol>
          {items.map((item, i) => (
            <li key={item.id} lang={item.voice.lang}>
              <details open={i === index}>
                <summary lang={item.titleLang}>
                  {item.title} <small>· ≈ {duration(narrationSeconds([item], rate))}</small>
                </summary>
                <button type="button" lang={lang} onClick={() => play(i)}>
                  {t("listen")}
                </button>
                <small lang={lang}>{hint}</small>
                <p id={"audio-" + i}>
                  {item.chunks.map((chunk, j) => (
                    <button
                      type="button"
                      className="passage"
                      key={j}
                      aria-current={index === i && part === j ? "step" : undefined}
                      onClick={() => play(i, j)}
                    >
                      {chunk}
                    </button>
                  ))}
                </p>
              </details>
            </li>
          ))}
        </ol>
        {skipped.length > 0 && (
          <>
            <small>{r("exclude")}</small>
            <ul>
              {skipped.map((s) => (
                <li key={s.id}>
                  <span lang={s.display_lang || s.sources[0]?.lang}>
                    {s.title}
                  </span>{" "}
                  ·{" "}
                  {[
                    ...new Set(
                      s.sources
                        .filter((source) => !source.social)
                        .map((source) => source.lang),
                    ),
                  ]
                    .join(", ")
                    .toUpperCase()}
                </li>
              ))}
            </ul>
          </>
        )}
      </details>
    </div>
  );
}
