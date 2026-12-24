import { useEffect, useRef, useState } from "react";
import { Headphones, Pause, Play, Square, SkipForward } from "lucide-react";
import type { Language, Story } from "./data";
import { translate } from "./i18n";
import { narration, narrationSeconds } from "./speech";

export function Listen({
  stories,
  lang,
}: {
  stories: Story[];
  lang: Language;
}) {
  const t = translate(lang);
  const [voices, updateVoices] = useState<SpeechSynthesisVoice[]>([]);
  const [rate, setRate] = useState(1);
  const [index, show] = useState(-1);
  const [paused, pause] = useState(false);
  const [error, fail] = useState(false);
  const generation = useRef(0);
  const active = useRef<SpeechSynthesisUtterance | null>(null);
  const synth = window.speechSynthesis;
  const items = narration(stories, lang, voices);
  const content = JSON.stringify(
    items.map((i) => [i.id, i.text, i.voice.voiceURI]),
  );
  function cancel() {
    generation.current++;
    if (active.current) {
      active.current = null;
      synth.cancel();
    }
  }
  function stop() {
    cancel();
    show(-1);
    pause(false);
  }
  useEffect(() => {
    if (!synth || !window.SpeechSynthesisUtterance) return;
    const refresh = () => updateVoices(synth.getVoices());
    refresh();
    synth.addEventListener("voiceschanged", refresh);
    window.addEventListener("pagehide", stop);
    return () => {
      synth.removeEventListener("voiceschanged", refresh);
      window.removeEventListener("pagehide", stop);
    };
  }, [synth]);
  useEffect(() => {
    show(-1);
    pause(false);
    fail(false);
    return cancel;
  }, [content]);
  function play(position: number) {
    stop();
    fail(false);
    const item = items[position];
    if (!item || !item.voice.localService) return;
    const id = generation.current;
    try {
      const utterance = new SpeechSynthesisUtterance(item.text);
      utterance.voice = item.voice;
      utterance.rate = rate;
      utterance.lang = item.voice.lang;
      utterance.onend = () => {
        if (id !== generation.current) return;
        active.current = null;
        play(position + 1);
      };
      utterance.onerror = () => {
        if (id !== generation.current) return;
        stop();
        fail(true);
      };
      active.current = utterance;
      show(position);
      synth.speak(utterance);
    } catch {
      stop();
      fail(true);
    }
  }
  if (!stories.length) return null;
  if (!items.length)
    return <small className="listen-note">{t("voiceUnavailable")}</small>;
  return (
    <div className="listen">
      {index === -1 ? (
        <button onClick={() => play(0)}>
          <Headphones size={17} />
          {t("listen")}
        </button>
      ) : (
        <>
          <button
            onClick={() => {
              // Pausing ends the utterance. Restart the current item on resume,
              // including on devices that do not implement speechSynthesis.pause.
              if (paused) play(index);
              else {
                cancel();
                pause(true);
              }
            }}
          >
            {paused ? <Play size={16} /> : <Pause size={16} />}
            {t(paused ? "continueAudio" : "pauseAudio")}
          </button>
          <span role="status">
            {index + 1} / {items.length}
          </span>
          <button
            aria-label={t("nextAudio")}
            title={t("nextAudio")}
            disabled={index >= items.length - 1}
            onClick={() => play(index + 1)}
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
        disabled={index >= 0}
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
        {t("audioLength")} · ≈ {Math.ceil(narrationSeconds(items, rate) / 60)}{" "}
        min
      </small>
      {error ? (
        <small role="alert">{t("voiceError")}</small>
      ) : (
        <small>
          {t("localAudio")} · {items.length}/{stories.length}
        </small>
      )}
    </div>
  );
}
