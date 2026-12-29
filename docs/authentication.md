# Signing in to Riscontro

## Upgrade an existing reader

Back up PostgreSQL and application secrets. Keep the same database, mode and OWNER_PASSWORD for the first start. Set PUBLIC_ORIGIN to the exact HTTPS origin shown in the browser. With an HTTPS origin the server sends Strict-Transport-Security for one year, for this host only. Serve the app, /auth and /api together at the root of that origin. Remove any proxy Basic challenge when switching to the new release.

1. Sign in with username **owner** and your existing password. The same reader ID keeps your budget, requests and schedule.
2. On the browser containing your previous saves, accept the optional import if you want to sync them. Old browser data cannot be recovered from a server backup.
3. Choose **Account → Link Authentik**, confirm your password and complete sign-in at Authentik. Sign out and check that both methods return to the same reader.

Using **Continue with Authentik** before linking creates a separate reader for an admitted identity. There is no automatic merge by name or email. An identity already in use cannot be linked to another reader.

## Choose who can sign in

- Local sign-in uses LOCAL_AUTH=true. Providing OWNER_PASSWORD enables it by default. Supply at least 24 random characters for initial setup. After bootstrap, you can remove the secret and keep LOCAL_AUTH=true in a native deployment. Live Compose sets LOCAL_AUTH=true. Unset OWNER_PASSWORD in the shell and remove it from any environment file, then recreate the app after the first successful login. Changing its value has no effect on an existing password.
- LOCAL_SIGNUP defaults to false. Create accounts with the CLI for a private installation. Enabling signup allows anyone who can reach the app to register. The server rejects open registration with a managed Svincolo token. Each admitted account has its own adjustable allowance, so also enforce an overall spending cap at the router.
- For OIDC alone remove OWNER_PASSWORD and set LOCAL_AUTH=false. Link existing local readers before disabling passwords. Keep a tested recovery path.
- With neither method configured, only an unmanaged loopback server without existing accounts can start. Its browser profiles remain local.

## Authentik

Create a dedicated confidential OAuth2/OIDC provider and restrict the application to eligible readers. Use an RSA signing certificate for RS256, a stable subject such as user UUID, scopes `openid profile` and one strict redirect URI. For example, use `https://news.example.org/auth/callback` with these settings.

```dotenv
PUBLIC_ORIGIN=https://news.example.org
OIDC_ISSUER=https://auth.example.org/application/o/riscontro/
OIDC_CLIENT_ID=riscontro-web
LOCAL_AUTH=true
LOCAL_SIGNUP=false
```

Supply OIDC_CLIENT_SECRET privately. Set OIDC_ALLOWED_SUBJECTS to a comma-separated list of exact subject IDs or OIDC_ALLOWED_GROUPS to exact group names present in the signed ID token's groups array. Either match grants access. For a personal server use a single subject and omit the group list. Preserve the issuer's exact trailing slash and check that discovery, keys and token endpoints are reachable without redirects from the server.

The authorization code flow uses PKCE, state, a nonce and a one-use browser cookie. Finish within five minutes. Do not log callback query strings. When a sign-in fails the server logs `Authentik sign-in failed:` with one of these causes: `discovery failed` or `token endpoint unreachable` for an outage, `token exchange refused` for a wrong client secret or an expired code, `token rejected`, `not admitted` for a person outside the admission lists, `refused by the provider` or `throttled`. The line never names the person. The app identifies the reader by issuer and subject. Changes to issuer or subject format can create separate identities.

## Recovery and revocation

Run the binary against the initialized database with the application's DATABASE_URL and RISCONTRO_MODE. Demo and live use separate schemas. Feed one password on standard input from a secret manager for the first two commands. Avoid interactive terminal echo and command-line passwords.

```sh
riscontro account-create USERNAME
riscontro account-password USERNAME
riscontro account-list
riscontro account-revoke READER_ID
riscontro account-disable READER_ID
riscontro account-enable READER_ID
```

Local passwords use Argon2id. Sessions expire after 30 days. Account settings allow revoking individual sessions. Changing a password there revokes other sessions. An administrator password reset revokes all sessions. The server throttles login attempts in five-minute windows. Apply per-client rate limits at the ingress as well.

Signing out leaves the Authentik session active. Provider membership is checked at sign-in. To remove access immediately, disable the Riscontro account too. This revokes sessions and deletes its schedule. Changing the public origin, local login switch, issuer, client ID or admission lists invalidates sessions on restart and clears schedules for readers without an enabled password login.
