import { expect, it } from "vitest";
import { chosenVoices, duration, remainingSeconds, voiceGroups } from "./speech";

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
  const items = ["one two", "one two three four", "five six seven"].map((text) => ({
    text, chunks: text.split(" "),
  }));
  expect(remainingSeconds(items, 1, 2, 1, false)).toBe(2);
  expect(remainingSeconds(items, 1, 2, 2, false)).toBe(1);
  expect(remainingSeconds(items, 1, 2, 1, true)).toBe(1);
  expect(remainingSeconds(items, 2, 2, 1, false)).toBe(1);
  expect(duration(65)).toBe("1:05");
});
