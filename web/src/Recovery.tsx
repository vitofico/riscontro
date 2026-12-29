import { Component, type ReactNode } from "react";
import { translate } from "./i18n";
import { readingLanguage } from "./sync";

/** Replaces the page when it cannot be drawn. A new session mounts a new one. */
export class Recovery extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  componentDidCatch(error: unknown) {
    console.error(error);
  }
  render() {
    if (!this.state.failed) return this.props.children;
    const t = translate(readingLanguage(document.documentElement.lang));
    return (
      <main className="wrap recovery">
        <p role="alert">{t("crashed")}</p>
        <button className="primary" onClick={() => location.reload()}>{t("refresh")}</button>{" "}
        <a href="/">{t("back")}</a>
      </main>
    );
  }
}
