// Schematic country locators. No individual incident is geocoded.
const landscape = [
  [
    "#D7E9DE",
    "M0 0 H360 V100 H0 Z"
  ],
  [
    "#F57448",
    "M128 43 A26 26 0 1 1 76 43 A26 26 0 1 1 128 43Z"
  ],
  [
    "#F8CD8C",
    "M0 65 Q45 43 90 55 T190 56 T300 45 L360 51 V100 H0Z"
  ],
  [
    "#78A899",
    "M0 34 Q25 35 64 58 T150 61 Q230 24 360 56 V100 H0Z"
  ],
  [
    "#356D66",
    "M0 58 C54 54 75 81 140 70 S262 25 360 80 V100 H0Z"
  ],
  [
    "#183E3E",
    "M0 84 Q75 55 163 86 T360 62 V100 H0Z M38 72 Q28 71 38 41 Q47 69 40 72 V85 H38 Z M46 74 Q40 73 47 51 Q54 74 48 74 V83 H46 Z M158 24 q4 -4 9 0 q5 -6 11 -3 q-6 0 -11 6 q-5 -4 -9 -3 Z M184 14 q4 -4 9 0 q5 -6 11 -3 q-6 0 -11 6 q-5 -4 -9 -3 Z"
  ],
  [
    "#FBF2D8",
    "M54 68 L64 62 L75 68 V74 H54 Z M77 72 V54 H81 V73 Z"
  ],
  [
    "#F57448",
    "M52 68 L64 60 L76 68 H73 L64 63 L55 68 Z M76 54 L79 47 L82 54Z"
  ]
] as const;
const country = {
  "IT": "M248 30 L253 25 L257 25 L259 20 L264 24 L269 19 L274 20 L278 15 L284 19 L292 19 L291 26 L286 25 L280 31 L283 38 L284 44 L291 48 L296 48 L295 50 L309 57 L309 61 L303 57 L298 58 L300 63 L296 67 L293 72 L289 71 L292 65 L289 60 L281 53 L275 51 L267 43 L265 36 L259 34 L253 39 L252 34 L248 34 L250 32Z M265 54 L270 51 L271 63 L265 66Z M275 74 L285 72 L291 72 L289 77 L289 82 L284 81 Z",
  "ES": "M246 33 L251 25 L264 27 L277 29 L286 29 L294 34 L308 37 L304 43 L297 47 L292 55 L294 58 L288 62 L284 69 L276 70 L267 74 L261 68 L255 65 L259 57 L257 52 L261 47 L260 41 L265 37 L260 34 L252 35 L249 38Z M298 54 L302 51 L305 53 L302 56Z M296 58 L298 57 L297 60Z M307 50 L310 51 L310 52Z"
};

export function QuietArt({area,small=false}:{area:string;small?:boolean}) {
  const shape = area === "IT" || area === "ES" ? country[area] : undefined;
  return <svg className="quiet-art" preserveAspectRatio="xMinYMid slice" viewBox={small ? "12 0 182 100" : "0 0 360 100"} aria-hidden="true">
    {landscape.map(([fill,d],i)=><path key={i} fill={fill} d={d}/>)}
    {shape && <>
      <circle cx="278" cy="50" r="44" fill="#FBF2D8"/>
      <circle cx="278" cy="50" r="41" fill="#D7E9DE"/>
      <path d={shape} fill="#356D66"/>
    </>}
  </svg>;
}
