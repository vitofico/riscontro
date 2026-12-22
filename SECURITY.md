# Security

Report vulnerabilities privately through [GitHub security advisories](https://github.com/vitofico/riscontro/security/advisories/new). Include a minimal synthetic example, affected revision, expected impact and installation mode. Do not send live passwords, tokens, private history or personal data.

Security fixes target the latest main revision. Run one owner per installation. Require TLS for remote access, a random owner password and a private database. Limit ingress to the TLS proxy and keep backups encrypted. Do not expose a development Vite server.

A compromised model or publisher can produce misleading content. The server validates links, constrains fetch destinations, separates social posts and checks citations. These checks do not prove truth. Model calls use no tools. The reader renders plain text.

Rotate the owner password and restart the app to revoke access. Revoke a router token at the router and replace it in the server configuration when managed inference is enabled. Never put tokens in a URL, browser storage, build argument or issue report.
