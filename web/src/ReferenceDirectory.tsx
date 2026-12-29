import type { Language, Story } from "./data";
import { SourceLink } from "./SourceLink";

const directories = new Map([
  ["camera", ["Camera dei deputati", "https://www.camera.it/leg19/410"]],
  [
    "congreso",
    [
      "Congreso de los Diputados",
      "https://www.congreso.es/es/opendata/diputados",
    ],
  ],
  [
    "madrid",
    [
      "Contratos públicos de Madrid",
      "https://www.contratos-publicos.comunidad.madrid/contratos",
    ],
  ],
  [
    "tcu",
    [
      "Tribunal de Cuentas",
      "https://www.tcu.es/es/fiscalizacion/actividad-fiscalizadora/resultados-de-las-fiscalizaciones/",
    ],
  ],
  [
    "aemet",
    ["AEMET", "https://www.aemet.es/es/eltiempo/prediccion/avisos?w=mapa"],
  ],
]);

export function ReferenceDirectory({
  story,
  lang,
}: {
  story: Story;
  lang: Language;
}) {
  const match = directories.get(story.directory ?? "");
  if (!match) return null;
  const notice = {
    fr: "Consultez le portail officiel. Ce lien ne fait pas partie des sources citées.",
    de: "Zum offiziellen Portal. Dieser Link gehört nicht zu den zitierten Quellen.",
    it: "Consulta il portale ufficiale. Il link non fa parte delle prove citate.",
    es: "Consulta el portal oficial. El enlace no forma parte de las fuentes citadas.",
    en: "Explore the official directory. This link is separate from cited evidence.",
  };
  return (
    <section className="lens">
      <small>{notice[lang]}</small>{" "}
      <SourceLink href={match[1]} lang={lang} label={match[0]} />
    </section>
  );
}
