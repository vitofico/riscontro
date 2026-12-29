import { expect, it } from "vitest";
import { listenOptions, passages, chosenVoices, duration, narrationSeconds, remainingPassage, voiceGroups } from "./speech";

it("honors per-language preferences only while that local voice is installed", () => {
  const voice = (lang: string, voiceURI: string, localService = true) =>
    ({ lang, voiceURI, localService } as SpeechSynthesisVoice);
  const a = voice("es-ES", "a");
  const b = voice("ES_MX", "b");
  const c = voice("fr", "c");
  const remote = voice("fr", "remote", false);
  const preferences = { es: "b", fr: "remote" };
  expect(chosenVoices(voiceGroups([remote, a, b, c]), preferences)).toEqual([b, c]);
  expect(chosenVoices(voiceGroups([remote, a, c]), preferences)).toEqual([a, c]);
});

it("estimates remaining time from the current passage at the chosen rate", () => {
  const current = remainingPassage(["one", "two three", "four"], 1, 4);
  expect(current.text).toBe("three four");
  const queue = [current, { text: "five six seven" }];
  expect(narrationSeconds(queue, 1)).toBe(2);
  expect(narrationSeconds(queue, 2)).toBe(1);
  expect(narrationSeconds([current], 1)).toBe(1);
  expect(remainingPassage(["one"], 1, 0).text).toBe("");
  expect(duration(65)).toBe("1:05");
});

it("keeps an amount with its unit and reads only the link host",()=>{
 const speech=passages("a".repeat(176)+" 25 EUR total https://example.org/story/extension","en");
 expect(speech[1]).toBe("25 EUR total example.org");
 expect(passages("a".repeat(125)+", "+"b ".repeat(45),"en")[0].endsWith(",")).toBe(true);
});

it("keeps the punctuation after a link",()=>{
  const read=(text:string)=>passages(text,"it");
  expect(read("Vedi https://example.org/a, e poi")).toEqual(["Vedi example.org, e poi"]);
  expect(read("Vedi https://example.org/a?b=1. Dopo")).toEqual(["Vedi example.org.","Dopo"]);
  expect(read("Fonte (https://www.bbc.co.uk/news/x). Dopo")).toEqual(["Fonte (www.bbc.co.uk).","Dopo"]);
});
it.each([
  ["it-IT",["Il dott. Rossi parla.","L’art. 5 della legge n. 104.","Parla l’on. Bianchi a S. Francisco."]],
  ["en_US",["Mr. Smith met Dr. Jones.","Don J. Trump spoke.","He likes art.","The lights are on.","In 2026."]],
  ["es",["La Sra. Díaz habla.","El Dr. Gil calla.","Según el art. 5 vale."]],
  ["fr",["M. Dupont parle.","Une œuvre d’art.","Selon l’art. 5 c’est non."]],
  ["de",["Dr. Weiß liest Nr. 5 vor.","Obst, z. B. Äpfel, hilft.","Das ist Kunst."]],
])("reads whole sentences in %s without halting after short forms",(lang,all)=>{
  expect(passages(all.join(" "),lang)).toEqual(all);
  expect([...paragraphEnds(all.join("\n"),lang)]).toEqual(all.map((_,i)=>i));
  // A line break always separates, also after an initial.
  expect(passages("Il voto di Mario R.\nseconda riga",lang)).toHaveLength(2);
});

import { regionalVoice, fitQueue } from "./speech";

it("matches regional local voices before a base-language fallback",()=>{
  const voices=["es-ES","es-MX","es_AR"].map(lang=>({lang,localService:lang!=="es_AR"}));
  expect(regionalVoice(voices,"ES_mx")).toBe(voices[1]);
  expect(regionalVoice(voices,"es-AR")).toBe(voices[0]);
});
it("fits complete stories into a time budget at the chosen speed",()=>{
  const items=[120,30,1].map(n=>({text:"word ".repeat(n)}));
  expect(fitQueue(items,1,1)).toEqual(items.slice(0,2));
  expect(fitQueue(items,1,2)).toEqual(items);
  expect(fitQueue(items,1,.5)).toEqual([]);
  expect(passages("One\n\nTwo","en")).toEqual(["One","Two"]);
});

import {pronounce,measuredRate,positionKey} from "./speech";
it("spells local initials without splitting acronyms spoken as words",()=>{
  expect(pronounce("EU NATO US","en-US")).toBe("E U NATO U S");
  expect(pronounce("UE ONU BCE","es")).toBe("U E ONU B C E");
});
it("learns only from plausible complete passages and rejects stale positions",()=>{
  let speed=150;
  for(let n=0;n<12;n++)speed=measuredRate(speed,"one two three four five",3,1);
  expect(speed).toBeCloseTo(100,-1);
  expect(measuredRate(speed,"one",60,1)).toBe(speed);
  expect(positionKey("e",1,"es",["x"])).not.toBe(positionKey("e",2,"es",["x"]));
  expect(positionKey("e",1,"es",["x"])).not.toBe(positionKey("e",1,"es",["y"]));
});

import {paragraphEnds} from "./speech";
it("pauses only after a paragraph even with duplicate sentences",()=>{
  expect([...paragraphEnds("First. Same.\nSame. Final.","en")]).toEqual([1,3]);
});

it("restores the listening choices of the device and ignores damaged ones",()=>{
  const defaults={rate:1,quiet:false,stopAfter:false,extended:false,voices:{}};
  for(const raw of [null,"","{","null","5","[]",'{"rate":9,"quiet":"yes","voices":{"it":3}}',"{\"voices\":null}"])
    expect(listenOptions(raw)).toEqual(defaults);
  const chosen={rate:1.5,quiet:true,stopAfter:true,extended:true,voices:{it:"second"}};
  expect(listenOptions(JSON.stringify(chosen))).toEqual(chosen);
});
