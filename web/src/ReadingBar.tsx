import { useEffect, useRef } from "react";
import { ArrowLeft } from "lucide-react";

export function ReadingBar({back, label, position, total}: {
  back: () => void;
  label: string;
  position: number;
  total: number;
}) {
  const bar = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const node = bar.current;
    const article = node?.closest("article");
    if (!node || !article) return;
    let last = window.scrollY;
    const update = () => {
      const top = article.getBoundingClientRect().top;
      // Ignore jitter from mobile browser chrome and small changes in layout.
      if (top >= -12 || window.scrollY < last - 8) node.removeAttribute("data-away");
      else if (window.scrollY > last + 12) node.dataset.away = "";
      else return;
      last = window.scrollY;
    };
    window.addEventListener("scroll", update, {passive: true});
    return () => window.removeEventListener("scroll", update);
  }, []);
  return <div className="reading-bar" ref={bar}>
    <button className="back back-brief" onClick={back}><ArrowLeft size={17}/>{label}</button>
    {total > 1 && position >= 0 && <small>{position + 1} / {total}</small>}
  </div>;
}
