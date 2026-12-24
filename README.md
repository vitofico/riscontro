<p align="center"><img src="web/public/mark.svg" width="56" alt=""></p>
<h1 align="center">Riscontro</h1>
<p align="center">
  <strong>Follow a story across newspapers, languages and time.</strong><br>
  A self-hosted reader in Italiano, Español and English. Optional AI through Svincolo.
</p>
<p align="center">
  <a href="#get-started">Get started</a> ·
  <a href="docs/sources.md">Sources</a> ·
  <a href="docs/operations.md">Self-hosting</a> ·
  <a href="PRIVACY.md">Privacy</a> ·
  <a href="LICENSE">AGPL-3.0-only</a>
</p>

![Italian reader showing a fictional Spanish housing vote, the original languages and a cited comparison](docs/assets/reader.png)

*The sample edition uses fictional reporting.* [See the mobile reader](docs/assets/mobile.png)

## One story, several perspectives

Open a story to see which reports agree, where coverage differs and what is still uncertain. Select a numbered reference to check the original headline or passage. Follow the timeline to earlier reporting or ask a question in your reading language.

- **Two places can feel like home.** Pin countries independently of language. Keep Italy and Spain in the same edition alongside world news and discoveries.
- **Learn by reading.** Opens, active reading time and visible cards passed over influence local recommendations. Inspect a recommendation, pause learning, reset it or read chronologically.
- **Pick up a thread.** Save a story, follow related events and see changes since you last read. Shared links open the event on the same installation.
- **Keep the evidence close.** Syndicated copies and translations can share a reporting origin. Bluesky leads stay separate. Free public feeds supply links, headlines and, for selected feeds, short excerpts.
- **Choose when to use AI.** Use a scoped router token in the current tab or configure a private server credential for scheduled preparation. Set a daily request allowance. Reading original sources, matching and following work without chat inference.

## Get started

With Docker Compose and OpenSSL, run the following in a fresh checkout. Save the generated password in a password manager before leaving the shell.

```sh
git clone https://github.com/vitofico/riscontro.git
cd riscontro
export OWNER_PASSWORD="$(openssl rand -hex 24)"
docker compose -f compose.yaml -f compose.live.yaml up -d --build
```

Open [the reader](http://127.0.0.1:3917) and sign in as **owner** with the value of OWNER_PASSWORD. Allow the first feed refresh to finish. The default Compose ports bind to loopback. Keep the same password for subsequent Compose commands. For remote access set PUBLIC_ORIGIN to your external HTTPS origin and use a TLS reverse proxy.

For a reproducible offline tour, set RISCONTRO_MODE=demo before starting the stack. The built-in edition has 22 reports and seven events. Try the housing vote, check the corrected tally, switch languages and open its timeline. The demo simulates usage and needs no model.

## What to expect

Install the web reader from a supporting browser. [Local accounts and Authentik](docs/authentication.md) support synced saves, follows, reading progress and preferences. Interest learning stays on each device. If upgrading, sign in as **owner** first and choose **Account → Link Authentik** to keep your existing reader. The server retains a rolling catalogue, so a saved link can expire. A native Android client is planned.

The original headlines stay in their published languages. AI comparisons and answers use your selected language. Some feeds supply only a title. Single-source reports are common. Matching, provenance and translations can be wrong. Check the original reporting before relying on a claim. Citation validation checks references and evidence anchors, and cannot determine whether a conclusion is true.

## Project

[Operations and development](docs/operations.md) · [API](docs/api.md) · [Source policy](docs/sources.md) · [Product direction](docs/product.md) · [Architecture proposal](docs/architecture.md)

Read [Contributing](CONTRIBUTING.md) and the [CLA](CLA.md) before submitting a patch. Report vulnerabilities [privately](SECURITY.md). See [NOTICE](NOTICE) for third-party credits.
