import { useId } from "react";

const series = (length: number) => Array.from({ length }, (_, i) => i);
const ink = "#163d40";

function Block({ x, y, w, c }: { x: number; y: number; w: number; c: string }) {
  return (
    <g transform={`translate(${x} ${y})`}>
      <path d={`M0 0h${w}v190H0Z`} fill={c} />
      <path d={`M0 0l-28 16v180H0Z`} fill={ink} />
      <path d={`M-2 0h${w + 5}v6H-2Zm8 -17h14V0H6Z`} fill={ink} />
      {series(5).map((j) => (
        <g key={j} transform={`translate(0 ${j * 37 + 12})`}>
          {series(Math.floor(w / 24)).map((i) => (
            <path
              key={i}
              d={`M${8 + i * 24} 0h12v24h-12ZM${10 + i * 24} 2v10h2V2Z`}
              fillRule="evenodd"
              fill={ink}
            />
          ))}
          <path
            d={`M2 25h${w - 4}v3H2Zm0 -11h${w - 4}`}
            stroke={ink}
            strokeWidth="1.5"
            fill={ink}
          />
          <path
            d={`M3 19h${w - 6}`}
            stroke={ink}
            strokeWidth="10"
            strokeDasharray="1 3"
          />
        </g>
      ))}
    </g>
  );
}

function City() {
  return (
    <>
      <path d="M0 160Q80 125 202 142T460 130T760 110V220H0" fill="#709b96" />
      {series(19).map((i) => (
        <rect
          key={i}
          x={i * 40}
          y={90 + 35 * Math.cos(i * 1.6)}
          width="42"
          height="130"
          fill="#699089"
        />
      ))}
      <path
        d="M325 160V64h4Q332 38 344 36l3-24 3 24Q363 42 365 64h4v96M315 66h64"
        fill={ink}
        stroke={ink}
        strokeWidth="3"
      />
      <path d="M336 73v17m10-17v17m10-17v17" stroke="#f8d2a3" strokeWidth="4" />
      {(
        [
          [-5, 24, 112, "#de653c"],
          [133, 57, 79, "#f3be80"],
          [228, 99, 82, "#e47846"],
          [325, 126, 76, "#ffc794"],
          [415, 105, 82, "#f39763"],
          [514, 79, 78, "#edc28a"],
          [609, 40, 81, "#d65638"],
          [703, 14, 90, "#f0aa68"],
        ] as const
      ).map(([x, y, w, c]) => (
        <Block key={x} {...{ x, y, w, c }} />
      ))}
      {[102, 180, 283, 480, 572, 648].map((x) => (
        <ellipse
          key={x}
          cx={x}
          cy={175 + Math.sin(x) * 32}
          rx="17"
          ry="53"
          fill={ink}
        />
      ))}
    </>
  );
}

function Landscape({ id }: { id: string }) {
  return (
    <>
      <path
        d="M0 104L125 43l95 38 50-17 140 50L660 41l100 48v120H0"
        fill="#7fa7a1"
      />
      <path d="M0 130Q180 56 370 119T760 72V200H0" fill="#367567" />
      {id === "rail-pass" && (
        <g>
          <path d="M0 75H400q36 0 84 46q10 16-25 16H0" fill="#faf2d4" />
          <path d="M0 112H474l10 10H0M390 81h32l30 20h-45Z" fill="#cb4e38" />
          <path
            d="M0 92H390"
            stroke={ink}
            strokeWidth="17"
            strokeDasharray="23 5"
          />
          <path d="M0 139H760" stroke={ink} strokeWidth="13" />
          <path
            d="M0 194Q60 90 120 194T240 194T360 194T480 194T600 194T720 194"
            fill="none"
            stroke={ink}
            strokeWidth="18"
          />
        </g>
      )}
      {id === "grid" && (
        <>
          {[150, 365, 605].map((x) => (
            <g
              key={x}
              transform={`translate(${x} 12)`}
              fill="none"
              stroke={ink}
              strokeWidth="5"
            >
              <path d="M-39 180 0 0 39 180M-48 54H48L0 29 -48 54M-20 99 23 119 -34 156M20 99 -23 119 34 156" />
              <path
                d="M-240 54Q-130 110-48 54M-150 54Q-40 112 48 54"
                strokeWidth="2"
              />
            </g>
          ))}
        </>
      )}
      {id === "ocean" &&
        series(8).map((i) => (
          <path
            key={i}
            d={`M0 ${79 + i * 14}q50 ${-45 + i * 4} 100 0t100 0t100 0t100 0t100 0t100 0t100 0t100 0v180H0`}
            fill={["#70c3c0", "#348597", "#1c6278", ink][Math.floor(i / 2)]}
            stroke="#bce9d8"
            strokeWidth="2"
          />
        ))}
      {id === "seeds" &&
        series(9).map((i) => (
          <g
            key={i}
            transform={`translate(${i * 85 + 30} 196) rotate(${Math.sin(i) * 18})`}
            fill={ink}
          >
            <path d="M0 0V-145" stroke={ink} strokeWidth="5" />
            {series(4).map((n) => (
              <path
                key={n}
                transform={`translate(0 ${-n * 31 - 25})`}
                d="M0 0q-40 1-41-34Q-3-31 0 0Q41 1 41-34Q3-31 0 0"
              />
            ))}
          </g>
        ))}
    </>
  );
}

export function Artwork({
  id,
  small = false,
}: {
  id: string;
  small?: boolean;
}) {
  const key = useId();
  return (
    <svg
      className={small ? "thumb" : "banner"}
      aria-hidden="true"
      viewBox={small ? "257 0 226 185" : "0 0 740 185"}
      preserveAspectRatio="xMidYMid slice"
    >
      <defs>
        <filter id={key}>
          <feTurbulence
            type="fractalNoise"
            baseFrequency=".59"
            numOctaves="3"
            stitchTiles="stitch"
          />
        </filter>
      </defs>
      <path
        fill={
          id === "ocean" ? "#ffcd97" : id === "seeds" ? "#f0c77e" : "#cfe1d7"
        }
        d="M0 0H740V185H0Z"
      />
      <circle cx={small ? 402 : 443} cy="65" r="44" fill="#f0643c" />
      <path
        d="M213 33q7-4 12 3 5-7 12-4m15-14q7-4 12 3 5-7 12-4m205 28q6-4 12 3 4-6 10-4"
        stroke={ink}
        fill="none"
        strokeWidth="2"
      />
      {id.startsWith("rent") ? <City /> : <Landscape id={id} />}
      <path
        d="M0 0h740v185H0Z"
        filter={`url(#${key})`}
        opacity=".24"
        style={{ mixBlendMode: "multiply" }}
      />
    </svg>
  );
}

export function Print({ id }: { id: string }) {
  const n = [...id].reduce((a, c) => (a * 31 + c.charCodeAt(0)) >>> 0, 0);
  const colors = ["#dceae0", "#f4e4bc", "#fed6bc", "#d5e0e7"];
  return (
    <svg className="thumb" aria-hidden="true" viewBox="0 0 110 86">
      <path d="M0 0H110V86H0Z" fill={colors[n % 4]} />
      <circle
        cx={28 + (n % 55)}
        cy={20 + (n % 25)}
        r={13 + (n % 17)}
        fill="#e36141"
      />
      {series(18).map((i) => (
        <path
          key={i}
          d={`M-8 ${(n % 32) + i * 4} Q${n % 100} ${90 + i * 2} 123 ${(n % 55) + i * 4}`}
          stroke={ink}
          strokeWidth="2"
          fill="none"
        />
      ))}
    </svg>
  );
}
