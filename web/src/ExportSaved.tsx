import { useEffect, useState } from "react";
import { Download } from "lucide-react";
import { downloadSaved, type ExportOptions } from "./offline";
import { readerCopy } from "./readerCopy";
import { translate } from "./i18n";
import type { Language, Story } from "./data";

export function ExportSaved({
  stories,
  events,
  lang,
  live,
  onDownload,
}: {
  stories: Story[];
  events: Story[];
  lang: Language;
  live: boolean;
  onDownload: () => void;
}) {
  const r = readerCopy(lang),
    t = translate(lang);
  const [options, setOptions] = useState<ExportOptions>({});
  const [appearance, setAppearance] = useState(false);
  const [file, setFile] = useState<ReturnType<typeof downloadSaved>>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!file) return;
    const release = () => setFile(undefined);
    const timer = window.setTimeout(release, 30000);
    window.addEventListener("pagehide", release);
    return () => {
      window.removeEventListener("pagehide", release);
      window.clearTimeout(timer);
      URL.revokeObjectURL(file.url);
    };
  }, [file]);
  function start() {
    const { typeface, measure } = document.documentElement.dataset;
    try {
      setFile(
        downloadSaved(stories, events, lang, live, {
          ...options,
          sans: appearance && typeface === "sans",
          narrow: appearance && measure === "narrow",
        }),
      );
      setFailed(false);
    } catch {
      setFile(undefined);
      setFailed(true);
      return;
    }
    onDownload();
  }
  return (
    <div className="export-saved">
      <button
        className="download-saved"
        aria-describedby="offline-note"
        onClick={start}
      >
        <Download size={16} /> {t("offline")} · {stories.length}
      </button>
      <small id="offline-note">{t("fileNote")}</small>
      <details>
        <summary>{r("options")}</summary>
        {(["current", "noUrls", "noTime", "neutral", "revisit"] as const).map(
          (key) => (
            <label key={key}>
              <input
                type="checkbox"
                checked={!!options[key]}
                disabled={key === "revisit" && options.noUrls}
                onChange={(e) => {
                  setOptions({
                    ...options,
                    [key]: e.target.checked,
                    ...(key === "noUrls" && e.target.checked
                      ? { revisit: false }
                      : {}),
                  });
                  setFile(undefined);
                }}
              />
              {r(key)}
            </label>
          ),
        )}
        <label>
          <input
            type="checkbox"
            checked={appearance}
            onChange={(e) => {
              setAppearance(e.target.checked);
              setFile(undefined);
            }}
          />
          {r("appearance")}
        </label>
      </details>
      <div role="status">
        {failed
          ? r("failed")
          : file && (
              <>
                {r("started")} ·{" "}
                <a href={file.url} download={file.filename}>
                  {r("manual")}
                </a>
              </>
            )}
      </div>
    </div>
  );
}
