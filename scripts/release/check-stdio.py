"""Exercise the packaged stdio adapter against a temporary HTTP fixture on loopback."""
import base64
import json
import os
import secrets
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer

token = base64.b64encode(secrets.token_bytes(32)).decode()
seen = []


class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        if (self.path != "/mcp" or self.headers["Authorization"] != f"Bearer {token}" or
                self.headers["Host"] != f"127.0.0.1:{self.server.server_port}"):
            self.send_error(403)
            return
        size = int(self.headers["Content-Length"])
        if not 0 < size <= 8192:
            self.send_error(413)
            return
        request = json.loads(self.rfile.read(size))
        seen.append(request["method"])
        payload = b"" if "id" not in request else json.dumps(
            {"jsonrpc": "2.0", "id": request["id"], "result": {}}).encode()
        self.send_response(200 if payload else 202)
        self.send_header("Content-Length", str(len(payload)))
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(payload)


with HTTPServer(("127.0.0.1", 0), Fixture) as server:
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        env = dict(os.environ, OPENPLAYER_MCP_PORT=str(server.server_port), OPENPLAYER_MCP_TOKEN=token)
        command = [*sys.argv[1:], "--mcp-stdio"]
        data = (b'{"jsonrpc":"2.0","id":1,"method":"initialize"}\n'
                b'{"jsonrpc":"2.0","method":"notifications/initialized"}\r\n'
                b'{"jsonrpc":"2.0","id":2,"method":"tools/list"}\n')
        run = subprocess.run(command, input=data, capture_output=True, timeout=30, env=env)
        if (run.returncode or seen != ["initialize", "notifications/initialized", "tools/list"] or
                [json.loads(line)["id"] for line in run.stdout.splitlines()] != [1, 2] or
                token.encode() in run.stdout + run.stderr):
            raise RuntimeError(f"Check redirected handles and HTTP forwarding. Exit code {run.returncode}")
        invalid = subprocess.run(command, input=b"x" * 8193 + b"\n", capture_output=True, timeout=30, env=env)
        if not invalid.returncode or invalid.stdout or len(seen) != 3:
            raise RuntimeError("Invalid request was not rejected")
        print("Packaged stdio adapter passed redirected input, notification, response and size checks")
    finally:
        server.shutdown()
        thread.join()
