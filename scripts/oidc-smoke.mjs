// Run from the repository root against an isolated test database. The test
// links a fresh issuer to the test owner and never removes existing links.
import { createHash, generateKeyPairSync, randomBytes, sign } from 'node:crypto'
import { spawn } from 'node:child_process'
import { createServer } from 'node:http'
import { once } from 'node:events'
import { setTimeout as sleep } from 'node:timers/promises'

function check(value, message) {
  if (!value) throw new Error(message)
}
const password = process.env.RISCONTRO_TEST_PASSWORD
const database = process.env.DATABASE_URL
check(database && password, 'Set DATABASE_URL and RISCONTRO_TEST_PASSWORD for an isolated test database')
const random = () => randomBytes(24).toString('base64url')
const encode = data => Buffer.from(JSON.stringify(data)).toString('base64url')
const secret = random()
const client = 'riscontro-test'
const { privateKey, publicKey } = generateKeyPairSync('rsa', { modulusLength: 2048 })
const jwk = { ...publicKey.export({ format: 'jwk' }), alg: 'RS256', use: 'sig', kid: 'test' }
const codes = new Map()
let exchanges = 0
const browser = new Map()
const host = '127.0.0.1'
async function listen(server) {
  server.listen(0, host)
  await once(server, 'listening')
  return host + ':' + server.address().port
}
const portProbe = createServer()
const bind = await listen(portProbe)
await new Promise(resolve => portProbe.close(resolve))
const origin = 'http://' + bind
const redirect = origin + '/auth/callback'

const mock = createServer(async (req, res) => {
  function json(data) {
    res.writeHead(200, { 'Content-Type': 'application/json' })
    res.end(JSON.stringify(data))
  }
  try {
    if (req.url === prefix + '.well-known/openid-configuration') {
      return json({
        issuer, authorization_endpoint: issuer + 'authorize', token_endpoint: issuer + 'token',
        jwks_uri: issuer + 'keys', response_types_supported: ['code'], subject_types_supported: ['public'],
        id_token_signing_alg_values_supported: ['RS256'], code_challenge_methods_supported: ['S256'],
        token_endpoint_auth_methods_supported: ['client_secret_basic'],
      })
    }
    if (req.url.startsWith(prefix + 'authorize?')) {
      res.writeHead(200, { 'Content-Type': 'text/plain' })
      return res.end('Mock provider')
    }
    if (req.url === prefix + 'keys') return json({ keys: [jwk] })
    check(req.url === prefix + 'token' && req.method === 'POST', 'Unexpected route')
    check(req.headers.authorization === 'Basic ' + Buffer.from(client + ':' + secret).toString('base64'), 'Client authentication')
    exchanges++
    let raw = ''
    for await (const chunk of req) raw += chunk
    const params = new URLSearchParams(raw)
    const code = params.get('code')
    const transaction = codes.get(code)
    codes.delete(code)
    check(transaction && params.get('redirect_uri') === redirect, 'Callback mismatch')
    check(params.get('grant_type') === 'authorization_code', 'Wrong grant')
    const proof = createHash('sha256').update(params.get('code_verifier')).digest('base64url')
    check(proof === transaction.challenge, 'PKCE mismatch')
    const now = Math.floor(Date.now() / 1000)
    const { badSignature, ...overrides } = transaction.overrides
    const data = encode({ kid: 'test', alg: 'RS256', typ: 'JWT' }) + '.' + encode({
      iss: issuer, sub: 'linked-owner', aud: client, iat: now, exp: now + 300,
      name: 'Test reader', groups: ['readers'], nonce: transaction.nonce, ...overrides,
    })
    const signature = sign('RSA-SHA256', Buffer.from(data + (badSignature ? '!' : '')), privateKey).toString('base64url')
    json({ id_token: data + '.' + signature, access_token: random(), token_type: 'Bearer', expires_in: 300 })
  } catch {
    res.writeHead(400)
    res.end()
  }
})
const prefix = '/application/o/' + random() + '/'
const issuer = 'http://' + await listen(mock) + prefix
const child = spawn('target/debug/riscontro', [], {
  env: {
    BIND: bind, PUBLIC_ORIGIN: origin, OWNER_PASSWORD: password, DATABASE_URL: database,
    OIDC_ISSUER: issuer, OIDC_CLIENT_ID: client, OIDC_CLIENT_SECRET: secret,
    OIDC_ALLOWED_GROUPS: 'readers', RISCONTRO_MODE: 'demo',
  },
  stdio: ['ignore', 'ignore', 'pipe'],
})
let log = ''
child.stderr.setEncoding('utf8').on('data', chunk => { log += chunk })
let stopped = false
child.on('error', () => { stopped = true })
child.on('exit', () => { stopped = true })

async function request(path, body, session) {
  const headers = { Cookie: [...browser].map(([key, val]) => key + '=' + val).join('; ') }
  if (body) Object.assign(headers, { Origin: origin, 'Content-Type': 'application/json' })
  if (session) headers['X-Riscontro-Session'] = session
  const response = await fetch(origin + path, {
    redirect: 'manual', headers, method: body ? 'POST' : 'GET',
    body: body && JSON.stringify(body), signal: AbortSignal.timeout(15000),
  })
  for (const cookie of response.headers.getSetCookie()) {
    const pair = cookie.split(';')[0]
    const key = pair.slice(0, pair.indexOf('='))
    if (/Max-Age=0/i.test(cookie)) browser.delete(key)
    else browser.set(key, pair.slice(key.length + 1))
  }
  return response
}

async function current() {
  const response = await request('/auth/session')
  check(response.ok, 'Cannot fetch session')
  return (await response.json()).user
}

async function start() {
  const response = await request('/auth/login/oidc')
  check(response.status === 303, 'Expected OIDC login redirect')
  return response.headers.get('location')
}

function callback(url, overrides = {}) {
  const auth = new URL(url)
  const p = auth.searchParams
  check(auth.origin + auth.pathname === issuer + 'authorize', 'Unsafe authorization URL')
  check(p.get('client_id') === client && p.get('redirect_uri') === redirect, 'Invalid client configuration')
  check(p.get('code_challenge_method') === 'S256' && p.get('code_challenge'), 'Missing PKCE')
  check(p.get('state') && p.get('nonce') && p.get('response_type') === 'code', 'Missing transaction binding')
  const code = random()
  codes.set(code, { nonce: p.get('nonce'), challenge: p.get('code_challenge'), overrides })
  return '/auth/callback?' + new URLSearchParams({ code, state: p.get('state') })
}

// Each failure leaves exactly one line for the operator.
async function logged(label) {
  const line = 'Authentik sign-in failed: '
  for (let n = 0; n < 50 && !log.includes(line); n++) await sleep(20)
  const found = log.split('\n').filter(s => s.startsWith(line)).map(s => s.slice(line.length))
  check(found.length === 1 && found[0] === label, 'Expected the log label "' + label + '", got ' + JSON.stringify(found))
  log = ''
}

async function finish(path, success) {
  const result = await request(path)
  check(result.status === 303, 'Callback must redirect')
  const location = result.headers.get('location')
  check(success ? location === '/' : /^\/\?auth_error=(denied|expired)$/.test(location), 'Unexpected callback outcome')
}

try {
  let ready = false
  for (let n = 0; n < 100 && !stopped; n++) {
    try {
      ready = (await request('/auth/session')).ok
      if (ready) break
    } catch { /* Wait for the child to listen. */ }
    await sleep(100)
  }
  check(ready, 'Test server unavailable')
  const local = await request('/auth/login', { username: 'owner', password })
  check(local.ok, 'Local owner login failed')
  const owner = (await local.json()).user
  check(owner?.owner, 'Owner required')
  const linking = await request('/auth/link', { password }, owner.session)
  check(linking.ok, 'Link request failed')
  const link = (await linking.json()).url
  check(new URL(link).searchParams.get('prompt') === 'login', 'Link requires explicit login')
  await finish(callback(link), true)
  const linked = await current()
  check(linked?.id === owner.id && linked.linked, 'Existing owner not linked')
  check((await request('/auth/logout', {}, linked.session)).ok, 'Local logout failed')
  const unbound = callback(await start())
  const prior = exchanges
  browser.clear()
  await finish(unbound, false)
  check(exchanges === prior && !await current(), 'Missing browser binding')
  log = ''
  for (const [overrides, label] of [
    [{ groups: ['other'] }, 'not admitted'], [{ nonce: random() }, 'token rejected'],
    [{ aud: 'wrong' }, 'token rejected'], [{ badSignature: true }, 'token rejected'],
  ]) {
    await finish(callback(await start(), overrides), false)
    await logged(label)
    check(!await current(), 'Invalid token authorized')
  }
  const unknown = callback(await start())
  codes.clear()
  await finish(unknown, false)
  await logged('token exchange refused')
  const path = callback(await start())
  const before = new Map(browser)
  await finish(path, true)
  const user = await current()
  check(user?.id === owner.id && user.linked, 'OIDC account mismatch')
  check((await request('/auth/logout', {}, user.session)).ok, 'OIDC logout failed')
  browser.clear()
  for (const [k,v] of before) browser.set(k,v)
  const beforeReplay = exchanges
  await finish(path, false)
  check(exchanges === beforeReplay && !await current(), 'Replayed callback authorized')
  browser.clear()
  const verifier = randomBytes(32).toString('hex')
  const challenge = createHash('sha256').update(verifier).digest('hex')
  const mobile = '/auth/login/oidc?mobile_challenge='
  check((await request(mobile + 'bad')).status === 400, 'Invalid mobile challenge accepted')
  const { get } = await import('node:http')
  const external = (path, extra = {}) => new Promise((resolve, reject) => {
    get(origin + path, { headers: {
      'Sec-Fetch-Site': 'cross-site', 'Sec-Fetch-Dest': 'document', 'Sec-Fetch-Mode': 'navigate',
      'Accept-Language': 'it-IT,it;q=0.9', ...extra
    } }, response => {
      resolve(new Response(response, { status: response.statusCode, headers: response.headers }))
    }).on('error', reject)
  })
  check((await external('/auth/login/oidc')).status === 403, 'Unsolicited web login allowed')
  check((await external(mobile + 'bad')).status === 403, 'Invalid external challenge')
  check((await external(mobile + challenge, { 'Sec-Fetch-Dest': 'iframe' })).status === 403, 'Embedded login allowed')
  const page = await external(mobile + challenge)
  check(page.status === 200 && !page.headers.has('set-cookie'), 'External intent started a login')
  const html = await page.text()
  check(html.includes('Continua con Authentik') && html.includes('href="' + mobile + challenge + '"'), 'Missing mobile confirmation')
  const { checkMobileLogin } = await import('../web/smoke-mobile-login.mjs')
  await checkMobileLogin(origin, mobile + challenge, issuer)
  const auth = await request(mobile + challenge)
  const redirectResponse = await request(callback(auth.headers.get('location')))
  const app = new URL(redirectResponse.headers.get('location'))
  check(app.protocol === 'riscontro:' && app.host === 'auth' && app.pathname === '/callback', 'Unexpected mobile redirect')
  const code = app.searchParams.get('code')
  check(/^[0-9a-f]{64}$/.test(code) && !await current(), 'Browser received a mobile session')
  const exchange = '/auth/mobile/exchange'
  check((await request(exchange, { code, verifier: '0'.repeat(64) })).status === 401, 'Verifier mismatch accepted')
  const device = await request(exchange, { code, verifier })
  check(device.ok && (await device.json()).user.id === owner.id, 'Device identity changed')
  const active = await current()
  check(active?.id === owner.id && active.session !== owner.session, 'Missing independent mobile session')
  check((await request(exchange, { code, verifier })).status === 401, 'Mobile grant replayed')
  check((await request('/auth/logout', {}, active.session)).ok, 'Device logout failed')
  log = ''
  mock.close()
  mock.closeAllConnections()
  const outage = await request('/auth/login/oidc')
  check(outage.headers.get('location') === '/?auth_error=unavailable', 'An outage must not look like a refusal')
  await logged('discovery failed')
  console.log('OIDC link, signed login, group, nonce, audience, logout and replay checks passed')
} finally {
  if (!stopped) child.kill()
  mock.close()
  mock.closeAllConnections()
}
