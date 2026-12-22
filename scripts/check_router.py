"""Run from the project root. Only uses loopback and an ephemeral caller key."""
import http.server
import json
import os
from pathlib import Path
import secrets
import socket
import subprocess
import tempfile
import threading
import time


class ExampleModel(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers['content-length'])))
        assert self.path == '/v1/chat/completions'
        assert request['model'] == 'sample'
        assert not self.headers.get('authorization')
        # Svincolo may move the schema into the prompt for Ollama.
        if 'Con 178 votos a favor' in json.dumps(request):
            answer = {'claims': [{
                'kind': 'overview',
                'text': 'Il testo ha ottenuto 178 voti favorevoli.',
                'evidence': [{'source': 'es1', 'quote': 'Con 178 votos a favor'}]
            }]}
        else:
            answer = {'indices': [1, 0]}
        result = json.dumps({
            'id': 'example', 'object': 'chat.completion', 'created': 1, 'model': 'sample',
            'choices': [{'index': 0, 'finish_reason': 'stop', 'message': {
                'role': 'assistant', 'content': json.dumps(answer)}}],
            'usage': {'prompt_tokens': 100, 'completion_tokens': 9, 'total_tokens': 109}
        }).encode()
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(result)))
        self.end_headers()
        self.wfile.write(result)


with tempfile.TemporaryDirectory() as temp, http.server.HTTPServer(('127.0.0.1', 0), ExampleModel) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        port = sock.getsockname()[1]
    token = secrets.token_hex(32)
    key = Path(temp, 'caller.key')
    key.write_text(token + '\n')
    key.chmod(0o600)
    config = Path(temp, 'router.toml')
    config.write_text(f'''version = 1
[server]
listen = "127.0.0.1:{port}"
local_only = true
discover_by_default = false
[[upstream]]
name = "mock"
kind = "ollama"
base_url = "http://127.0.0.1:{server.server_port}/v1"
[[route]]
name = "middle"
upstream = "mock"
upstream_model = "sample"
locality = "local"
surfaces = {{ chat = "managed" }}
[[caller]]
name = "riscontro-test"
key_file = "{key}"
routes = ["middle"]
''')
    binary = os.getenv('SVINCOLO_BIN', '../svincolo/target/debug/svincolo')
    router = subprocess.Popen([binary, 'serve', '--config', config])
    try:
        for attempt in range(50):
            if router.poll() is not None:
                raise RuntimeError('router failed to start')
            try:
                with socket.create_connection(('127.0.0.1', port), timeout=.2):
                    break
            except OSError:
                time.sleep(.1)
        else:
            raise TimeoutError('router unavailable')
        subprocess.run(['cargo', 'test', '--locked', '--offline', '--', '--ignored',
                        'live_svincolo', 'routed_answers'],
                       env=dict(os.environ, RISCONTRO_TEST_SVINCOLO_BASE=f'http://127.0.0.1:{port}/v1',
                                RISCONTRO_TEST_SVINCOLO_ROUTE='middle', RISCONTRO_TEST_SVINCOLO_TOKEN=token),
                       check=True)
    finally:
        router.terminate()
        router.wait(timeout=10)
        server.shutdown()
