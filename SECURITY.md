# Security

Report vulnerabilities privately through [GitHub security advisories](https://github.com/vitofico/riscontro/security/advisories/new). Include a minimal synthetic example, affected revision, expected impact and installation mode. Do not send live passwords, tokens, private history or personal data.

Security fixes target the latest main revision. Require TLS for remote access and a private database. Use [restricted enrollment](docs/authentication.md) and cap spending at the router. Any admitted account may use managed inference. Limit ingress to the TLS proxy and keep backups encrypted. Do not expose a development Vite server.

A compromised model or publisher can produce misleading content. The server validates links, constrains fetch destinations, separates social posts and checks citations. These checks do not prove truth. Model calls use no tools. The reader renders plain text.

Disable compromised accounts with `riscontro account-disable READER_ID`. Reset local passwords through `account-password` and revoke provider access separately. Restarting with a different OWNER_PASSWORD does not rotate existing credentials. Redact cookies, callback queries and request bodies from logs. Revoke a router token at the router and replace it in the server configuration when managed inference is enabled. Never put tokens in a URL, browser storage, build argument or issue report.
