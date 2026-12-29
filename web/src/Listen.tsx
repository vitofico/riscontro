import { useEffect, useMemo, useRef, useState } from "react";
import {
  Headphones,
  ChevronLeft,
  ChevronRight,
  RotateCcw,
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
  pronounce,measuredRate,positionKey,listenOptions,listenRates,narration, narrationSeconds, remainingPassage, duration, fitQueue, chosenVoices, voiceGroups,
} from "./speech";
import "./listen.css";

const controls = {
  it: ["Voce locale", "Tempo rimasto", "Seleziona un passaggio per ascoltare da lì."],
  en: ["Local voice", "Time left", "Select a passage to listen from there."],
  es: ["Voz local", "Tiempo restante", "Selecciona un pasaje para escuchar desde ahí."],
  fr: ["Voix locale", "Temps restant", "Sélectionnez un passage pour commencer l’écoute à cet endroit."],
  de: ["Lokale Stimme", "Verbleibende Zeit", "Wähle einen Abschnitt, um dort mit dem Hören zu beginnen."],
};

const optionsKey = "riscontro.listen.options.1";
function storedOptions() {
  try { return listenOptions(localStorage.getItem(optionsKey)); } catch { return listenOptions(null); }
}

export function Listen({
  reader,
  stories,
  lang,
}: {
  reader?:string;
  stories: Story[];
  lang: Language;
}) {
  const t = translate(lang),
    r = readerCopy(lang);
  const [voiceLabel, remaining, hint] = controls[lang];
  const [voices, updateVoices] = useState<SpeechSynthesisVoice[]>([]);
  const [waiting, wait] = useState(true);
  const [single, only] = useState(false);
  const [options, setOptions] = useState(storedOptions);
  const { rate, quiet, stopAfter, extended, voices: preferences } = options;
  function choose(change: Partial<typeof options>) {
    const next = { ...options, ...change };
    setOptions(next);
    try { localStorage.setItem(optionsKey, JSON.stringify(next)); } catch { /* this visit only */ }
  }
  const stopAtEnd = useRef(stopAfter);
  const [index, show] = useState(-1);
  const [part, select] = useState(0);
  const [paused, pause] = useState(false);
  const [error, fail] = useState(false);
  const generation = useRef(0);
  const timer = useRef<number>(undefined);
  const tick = useRef<number>(undefined);
  const queue=useRef<HTMLOListElement>(null);
  const [following,follow]=useState(false);
  useEffect(()=>{
    if(!following)return;
    const list=queue.current;
    const target=list?.querySelector<HTMLElement>(".voice-passage[aria-current]");
    if(list && target && target.getClientRects().length){
      const row=target.getBoundingClientRect(),box=list.getBoundingClientRect();
      list.scrollTop+=row.top-box.top-(box.height-row.height)/2;
    }
  },[following,index,part]);
  const active = useRef<SpeechSynthesisUtterance | null>(null);
  const synth = window.speechSynthesis;
  const supported = !!synth && !!window.SpeechSynthesisUtterance;
  const groups = useMemo(() => voiceGroups(voices), [voices]);
  const selected = useMemo(() => chosenVoices(groups, preferences), [groups, preferences]);
  const [minutes, setMinutes] = useState(0);
  const [offset,setOffset]=useState(0);
  const [sleep,setSleep]=useState(0);
  const until=useRef(0);
  const [sample,limit,timerLabel,replaced]={
    en:["Sample","Queue limit","Sleep timer","Preferred voice unavailable"],
    it:["Prova","Limite coda","Spegnimento","Voce preferita non disponibile"],
    es:["Probar","Límite de cola","Temporizador","Voz preferida no disponible"],
    fr:["Écouter un extrait","Durée maximale","Minuterie","Voix préférée indisponible"],
    de:["Anhören","Zeitlimit","Schlaftimer","Bevorzugte Stimme nicht verfügbar"]
  }[lang];
  const playable = useMemo(
    () => narration(stories, lang, [...selected,...voices.filter(v=>!preferences[v.lang.toLowerCase().split(/[-_]/)[0]])], single, extended),
    [stories, lang, selected, voices, preferences, single, extended],
  );
  // A new speed refits the queue only once nothing is playing or paused.
  const [fitRate,refit]=useState(rate);
  if(index<0&&fitRate!==rate)refit(rate);
  const items=useMemo(()=>fitQueue(playable,minutes,fitRate),[playable,minutes,fitRate]);
  const content = useMemo(
    () => JSON.stringify(items.map((i) => [i.id, i.text, i.voice.voiceURI])),
    [items],
  );
  const skipped = stories.filter(
    (story) => !playable.some((item) => item.id === story.id),
  );
  const missing=[...new Set(skipped.flatMap(s=>s.sources.filter(a=>!a.social&&!groups.has(a.lang.split(/[-_]/)[0].toLowerCase())).map(a=>a.lang.toUpperCase())))].join(", ");
  const current = items[index];
  const [speeds,setSpeeds]=useState<Record<string,number>>({});
  const speed=(voice:SpeechSynthesisVoice)=>rate*(speeds[voice.voiceURI]??150)/150;
  const seconds=(item:{text:string},voice:SpeechSynthesisVoice)=>narrationSeconds([item],speed(voice));
  const storage=reader?"riscontro.listen."+reader+"."+lang:"";
  const mark=(item:typeof items[number])=>positionKey(item.id,stories.find(s=>s.id===item.id)!.version,item.voice.lang,item.chunks);
  function resume(item:typeof items[number]){
    if(!storage)return 0;
    try{
      const saved=JSON.parse(sessionStorage.getItem(storage)??"null");
      if(saved?.key===mark(item)&&Number.isInteger(saved.part)&&saved.part>0&&saved.part<item.chunks.length)return saved.part as number;
    } catch { /* session storage disabled */ }
    return 0;
  }
  function cancel() {
    generation.current++;
    window.clearInterval(tick.current);
    setOffset(0);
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
    window.addEventListener("focus",refresh);
    window.addEventListener("pagehide", stop);
    return () => {
      window.clearTimeout(timeout);
      synth.removeEventListener("voiceschanged", refresh);
      window.removeEventListener("focus",refresh);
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
    // A timer that ran out while nothing was playing must not end the new playback.
    if((!current||paused)&&until.current&&Date.now()>=until.current){
      until.current=0;
      setSleep(0);
    }
    speak(position, passage, hold);
  }
  // Start with the story that was being heard.
  function start() {
    const position=items.findIndex(item=>resume(item)>0);
    if(position<0)play(0);
    else play(position,resume(items[position]));
  }
  function speak(position: number, passage = 0, hold = false) {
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
      const utterance = new SpeechSynthesisUtterance(pronounce(item.chunks[passage],item.voice.lang));
      let started=0;
      let boundaries=false;
      utterance.voice = item.voice;
      utterance.rate = rate;
      utterance.lang = item.voice.lang;
      utterance.onboundary = event=>{
        if(id!==generation.current || event.charIndex<=0)return;
        boundaries=true;
        const scaled=Math.floor(event.charIndex*item.chunks[passage].length/Math.max(1,utterance.text.length));
        setOffset(Math.min(item.chunks[passage].length-1,scaled));
      };
      utterance.onend = () => {
        if (id !== generation.current) return;
        window.clearTimeout(timer.current);
        active.current = null;
        window.clearInterval(tick.current);
        if(started){
          const elapsed=(performance.now()-started)/1000;
          setSpeeds(old=>({...old,[item.voice.voiceURI]:measuredRate(old[item.voice.voiceURI]??150,item.chunks[passage],elapsed,rate)}));
        }
        if(storage)try{
          if(passage+1<item.chunks.length) sessionStorage.setItem(storage,JSON.stringify({key:mark(item),part:passage+1}));
          else sessionStorage.removeItem(storage);
        }catch { /* session storage disabled */ }
        if(until.current && Date.now()>=until.current){
          until.current=0;
          setSleep(0);
          if(passage+1<item.chunks.length)speak(position,passage+1,true);
          else if(!stopAtEnd.current)speak(position+1,0,true);
          else stop();
          return;
        }
        if (passage + 1 < item.chunks.length) {
          if(item.paragraphEnds.has(passage)){
            timer.current=window.setTimeout(()=>{if(id===generation.current)speak(position,passage+1)},350);
          }else speak(position, passage + 1);
        }
        else if (stopAtEnd.current) stop();
        else speak(position + 1);
      };
      utterance.onerror = failed;
      utterance.onstart = () => {
        started=performance.now();
        if (id !== generation.current) return;
        window.clearTimeout(timer.current);
        // Engines without boundary events still expose a running time estimate.
        window.clearInterval(tick.current);
        const length=item.chunks[passage].length;
        const estimated=Math.max(1,seconds({text:item.chunks[passage]},item.voice));
        tick.current=window.setInterval(()=>{
          if(!boundaries && id===generation.current){
            setOffset(Math.min(length-1,Math.floor(length*(performance.now()-started)/(1000*estimated))));
          }
        },1000);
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
  if (!playable.length && !single)
    return (
      <small className="listen-note">
        {waiting ? t("loading") : t("voiceUnavailable")+" "+missing}
      </small>
    );
  const currentSeconds = current ? seconds(remainingPassage(current.chunks, part, offset), current.voice) : 0;
  const ahead = stopAfter ? items.slice(0, current ? 0 : 1) : items.slice(index + 1);
  const totalSeconds = ahead.reduce((sum, item) => sum + seconds(item, item.voice), currentSeconds);
  return (
    <div className="listen">
      {items.length>0&&missing&&<small>{t("voiceUnavailable")} · {missing}</small>}
      <button
        disabled={!items.length}
        onClick={() => {
          if (!current) start();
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
          <div className="story-controls">
            <button
              aria-label={t("previousStory")}
              title={t("previousStory")}
              disabled={index <= 0}
              onClick={() => play(index - 1, 0, paused && !error)}
            >
              <SkipBack size={15} />
            </button>
            <button
              aria-label={t("nextAudio")}
              title={t("nextAudio")}
              disabled={index >= items.length - 1}
              onClick={() => play(index + 1, 0, paused && !error)}
            >
              <SkipForward size={15} />
            </button>
          </div>
          <div className="passage-controls" role="group" aria-label={r("passageLabel")}>
            <button aria-label={r("replayStory")} title={r("replayStory")}
              onClick={() => play(index)}>
              <RotateCcw size={16} />
            </button>
            <button disabled={part === 0} title={r("prevPassage")} aria-label={r("prevPassage")}
              onClick={() => play(index, part - 1, paused && !error)}>
              <ChevronLeft size={17} />
            </button>
            <div>
              <small>{r("passageLabel")} {part + 1} / {current.chunks.length}</small>
              <progress aria-label={r("passageLabel")} value={part + 1} max={current.chunks.length} />
            </div>
            <button disabled={part + 1 >= current.chunks.length}
              title={r("nextPassage")} aria-label={r("nextPassage")}
              onClick={() => play(index, part + 1, paused && !error)}>
              <ChevronRight size={17} />
            </button>
          </div>
          <button onClick={stop}>
            <Square size={15} />
            {t("stopAudio")}
          </button>
        </>
      )}
      <select
        aria-label={t("listenRate")}
        disabled={!!current && !paused}
        value={rate}
        onChange={(e) => choose({ rate: Number(e.target.value) })}
      >
        {listenRates.map((n) => (
          <option key={n} value={n}>
            {n}×
          </option>
        ))}
      </select>
      <small>
        {current ? remaining : t("audioLength")} · ≈{" "}
        {duration(totalSeconds)}
      </small>
      {!items.length && <small role="status">{waiting ? t("loading") : playable.length ? r("noneFits") : t("voiceUnavailable")+" "+missing}</small>}
      {error ? (
        <small role="alert">{t("voiceError")}</small>
      ) : (
        <small>
          {t("localAudio")} · {items.length}/{stories.length}
        </small>
      )}
      {current&&<small>{t("listen")} · {duration(currentSeconds)}</small>}
      {minutes>0&&!items.length&&<button onClick={()=>setMinutes(0)}>{limit} ×</button>}
      <details>
        <summary>
          {r("transcript")} · {r("exclude")} {skipped.length}
        </summary>
        <label>
          <input
            type="checkbox"
            checked={quiet}
            onChange={(e) => choose({ quiet: e.target.checked })}
          />
          {r("quiet")}
        </label>
        <label>
          <input
            type="checkbox"
            checked={stopAfter}
            onChange={(e) => {
              stopAtEnd.current = e.target.checked;
              choose({ stopAfter: e.target.checked });
            }}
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
            onChange={(e) => choose({ extended: e.target.checked })}
          />
          {r("extended")}
        </label>
        <label>{limit}
          <select disabled={!!current} value={minutes} onChange={e=>setMinutes(Number(e.target.value))}>
            {[0,5,10,15,30].map(n=><option key={n} value={n}>{n?n+" min":"∞"}</option>)}
          </select>
        </label>
        <label>{timerLabel}
          <select value={sleep} onChange={e=>{
            const n=Number(e.target.value);
            until.current=n?Date.now()+n*60000:0;
            setSleep(n);
          }}>
            {[0,5,10,15,30,60].map(n=><option key={n} value={n}>{n?n+" min":"—"}</option>)}
          </select>
        </label>
        {[...groups].map(([key, group]) => {
          const item = items.find((item) => group.includes(item.voice));
          if (!item) return null;
          return (
            <div key={key} className="voice-choice"><label>
              {voiceLabel} · {key.toUpperCase()}
              <select
                disabled={!!current}
                value={item.voice.voiceURI}
                onChange={(e) => choose({ voices: { ...preferences, [key]: e.target.value } })}
              >
                {group.map((voice) => (
                  <option key={voice.voiceURI} value={voice.voiceURI}>
                    {voice.name} ({voice.lang})
                  </option>
                ))}
              </select>
              </label>
              {preferences[key]&&!group.some(v=>v.voiceURI===preferences[key])&&<small role="status">{replaced} · {item.voice.name}</small>}
              <button type="button" disabled={!!current&&!paused} onClick={()=>{
                cancel();
                const clip=new SpeechSynthesisUtterance(item.chunks[0].slice(0,80));
                clip.voice=item.voice;
                clip.lang=item.voice.lang;
                clip.rate=rate;
                active.current=clip;
                synth.speak(clip);
              }}>{sample} · {item.voice.name}</button>
            </div>
          );
        })}
        <button type="button" className="follow-voice" aria-pressed={following} onClick={()=>follow(!following)}>
          {{en:"Follow spoken text",it:"Segui la lettura",es:"Seguir la lectura",de:"Lesetext folgen",fr:"Suivre la lecture"}[lang]}
        </button>
        <ol className="voice-queue" ref={queue} onWheel={()=>follow(false)} onTouchMove={()=>follow(false)}
          onPointerDown={e=>{if(e.target===e.currentTarget)follow(false)}}
          onKeyDown={e=>{if(["PageDown","PageUp","Home","End","ArrowUp","ArrowDown"].includes(e.key))follow(false)}}>
          {items.map((item, i) => (
            <li key={item.id} aria-current={index === i ? "step" : undefined}>
              <details open={i === index}>
                <summary>
                  <span lang={item.titleLang}>{item.title}</span>{" "}
                  <small>{item.voice.lang.toUpperCase()} · ≈ {duration(seconds(item, item.voice))}</small>
                </summary>
                <button type="button" onClick={() => play(i)}>
                  <Headphones size={16} /> {t("listen")}
                  <span className="visually-hidden" lang={item.titleLang}> · {item.title}</span>
                </button>
                {resume(item)>0&&<button type="button" onClick={()=>play(i,resume(item))}>{r("restart")} · {r("passageLabel")} {resume(item)+1}</button>}
                {item.chapters.map(({label,at})=><button type="button" className="prep" key={at} onClick={()=>play(i,at)}>
                  {at+1} · {label}
                </button>)}
                <small>{hint}</small>
                {item.chunks.map((chunk, j) => (
                  <button type="button" className="voice-passage" key={j}
                    aria-current={index === i && part === j ? "step" : undefined}
                    onClick={() => play(i, j)}>
                    <Play size={14} aria-hidden />
                    <span className="visually-hidden">{r("playPassage")} {j + 1} · </span>
                    <span lang={item.voice.lang}>{chunk}</span>
                  </button>
                ))}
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
