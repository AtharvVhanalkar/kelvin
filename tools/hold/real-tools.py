import json, os, subprocess, sys, tempfile, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
codex, kelvin, board, mode = sys.argv[1:5]
sys.stdout.reconfigure(encoding="utf-8", errors="replace")
p = subprocess.Popen([kelvin, "mcp", board], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
def rpc(i, m, a):
    p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": i, "method": m, "params": a}) + "\n"); p.stdin.flush()
    while True:
        r = json.loads(p.stdout.readline())
        if r.get("id") == i: return r["result"]
rpc(1, "initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "codex", "version": "1"}})
tools = rpc(2, "tools/list", {})["tools"]; p.stdin.close(); print('ended', p.wait(20))
for t in tools: print("TOOL", t["name"], t.get("annotations"))
root = Path(tempfile.mkdtemp(prefix="real é ")); work = root / "work"; work.mkdir(); (root / "h").mkdir()
seen = []
class M(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self): self.send_response(404); self.end_headers()
    def do_POST(self):
        seen.append(json.loads(self.rfile.read(int(self.headers["content-length"]))))
        items = [{"type": "function_call", "call_id": f"k{i}", "namespace": "mcp__kelvin", "name": t["name"], "arguments": "{}"} for i, t in enumerate(tools)] if len(seen) == 1 else [{"type": "message", "role": "assistant", "id": "m", "content": [{"type": "output_text", "text": "DONE"}]}]
        self.send_response(200); self.send_header("content-type", "text/event-stream"); self.end_headers()
        def ev(k, **a): self.wfile.write(f"event: {k}\ndata: {json.dumps({'type': k, **a})}\n\n".encode())
        ev("response.created", response={"id": "r"})
        for i, it in enumerate(items): ev("response.output_item.done", output_index=i, item=it)
        ev("response.completed", response={"id": f"r{len(seen)}", "usage": {"input_tokens": 1, "output_tokens": 1, "total_tokens": 2}})
s = ThreadingHTTPServer(("127.0.0.1", 0), M); threading.Thread(target=s.serve_forever, daemon=True).start()
q = json.dumps
S = ['approval_policy="never"', f'sandbox_mode="{mode}"', f"mcp_servers.kelvin.command={q(kelvin)}", f'mcp_servers.kelvin.args=["mcp",{q(board)}]', "mcp_servers.kelvin.required=true", 'mcp_servers.kelvin.omit_tools_from=["deferred","code_mode"]', 'model="gpt-6.3-astra"', 'model_provider="fake"', f'model_providers.fake={{name="fake",base_url="http://127.0.0.1:{s.server_port}/v1",wire_api="responses",request_max_retries=0,stream_max_retries=0}}']
a = [codex, "exec", "--json", "--ignore-user-config", "--skip-git-repo-check", "-C", str(work), "--disable", "shell_tool"]
for x in S: a += ["-c", x]
clean = {k: os.environ[k] for k in ("PATH", "PATHEXT", "COMSPEC", "SYSTEMROOT", "SYSTEMDRIVE", "USERNAME", "USERDOMAIN", "USERPROFILE", "HOMEDRIVE", "HOMEPATH", "PROGRAMFILES", "PROGRAMDATA", "LOCALAPPDATA", "APPDATA", "TEMP", "TMP", "POWERSHELL", "PWSH", "HOME", "LANG") if k in os.environ}
probe = subprocess.run([kelvin, "mcp", board], input=json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "codex", "version": "1"}}}) + "\n", capture_output=True, text=True, encoding="utf-8", errors="replace", env=clean, cwd=work)
print("CLEAN ENV", probe.returncode, probe.stdout[:200], "ERR", probe.stderr[-600:])
r = subprocess.run(a + ["-"], input="hi", capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=150, env={**os.environ, "CODEX_HOME": str(root / "h")})
print("exit", r.returncode, "DONE" in r.stdout, r.stderr[-2500:])
for b in seen[1:2]:
    for it in b["input"]:
        if it["type"].endswith("_output"): print("ANSWER", tools[int(it["call_id"][1:])]["name"], json.dumps(it["output"])[:260])

if len(sys.argv) > 5:
    one = subprocess.Popen([kelvin, "mcp", board], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
    ask = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "codex", "version": "1"}}}) + "\n"
    one.stdin.write(ask); one.stdin.flush(); one.stdout.readline(); one.kill(); one.wait(); time.sleep(1)
    two = subprocess.run([kelvin, "mcp", board], input=ask, capture_output=True, text=True, encoding="utf-8", errors="replace")
    print("AFTER A KILL", two.returncode, two.stdout[:80], "ERR", two.stderr[-300:])
