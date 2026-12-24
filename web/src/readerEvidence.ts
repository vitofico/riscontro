import type { Article, Claim } from "./data";

const publicKinds = new Set([
  "agreement",
  "disputed",
  "emphasis",
  "correction",
  "uncertain",
  "overview",
]);
export const publishable = (claim: Claim) => publicKinds.has(claim.kind);

export function indexReports(sources: Article[]) {
  const byId = new Map<string, number>();
  sources.forEach((s, i) => {
    if (!byId.has(s.id)) byId.set(s.id, i);
  });
  return byId;
}

export function evidenceFor(
  claim: Claim,
  sources: Article[],
  byId: Map<string, number>,
) {
  const refs = [...new Set(claim.sources)].map((id) => {
    const index = byId.get(id) ?? -1;
    return { index, source: sources[index] };
  });
  if (!refs.length || refs.some((r) => !r.source || r.source.social))
    return null;
  return refs;
}

export function paragraphs(text: string) {
  return text
    .split(/(?:\r?\n[ \t]*){2,}/)
    .map((line) => line.trim())
    .filter(Boolean);
}
