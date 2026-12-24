import { chromium } from "playwright";
import assert from "node:assert/strict";

// Walk from a different site into the login page, then follow the first-party
// confirmation. Stop at the mock issuer, before any user interaction there.
export async function checkMobileLogin(origin, path, issuer) {
  const browser = await chromium.launch({
    channel: process.env.CHROME_CHANNEL || "chrome",
  });
  try {
    const page = await browser.newPage({
      locale: "it-IT",
      viewport: { width: 360, height: 740 },
    });
    page.setDefaultTimeout(8000);
    const launch = origin.replace("127.0.0.1", "localhost") + "/launch";
    await page.route(launch, (route) =>
      route.fulfill({
        contentType: "text/html",
        body: `<a href="${origin}${path}">Riscontro</a>`,
      }),
    );
    await page.goto(launch);
    await page.getByText("Riscontro").click();
    const next = page.getByRole("link", { name: "Continua con Authentik" });
    await next.waitFor();
    assert.equal(await next.getAttribute("href"), path);
    await next.click();
    await page.getByText("Mock provider").waitFor();
    assert.ok(page.url().startsWith(issuer + "authorize?"));
  } finally {
    await browser.close();
  }
}
