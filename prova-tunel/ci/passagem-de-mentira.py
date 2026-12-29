import http.server
import json
import sys


class Answer(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        return

    def do_HEAD(self):
        self.send_response(200)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def do_GET(self):
        self.reply({"data": []})

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        path = self.path.split("?")[0]
        asked = json.loads(body or b"{}") if path.startswith("/v1/messages") else {}
        texts = []
        for message in asked.get("messages", []):
            if message.get("role") != "user":
                continue
            content = message.get("content")
            parts = [content] if isinstance(content, str) else [part.get("text", "") for part in content]
            texts += [word for word in ("PRIMEIRA-MENSAGEM", "SEGUNDA-MENSAGEM") if any(word in part for part in parts)]
        print(f"{path} modelo={asked.get('model')} viu={sorted(set(texts))}", file=sys.stderr, flush=True)
        if path.endswith("count_tokens"):
            return self.reply({"input_tokens": 10})
        if not path.startswith("/v1/messages"):
            return self.reply({})
        said = "RESPOSTA-DE-MENTIRA"
        message = {
            "id": "msg_teste", "type": "message", "role": "assistant", "model": asked.get("model"), "content": [],
            "stop_reason": None, "stop_sequence": None, "usage": {"input_tokens": 10, "output_tokens": 1},
        }
        if not asked.get("stream"):
            return self.reply(message | {"content": [{"type": "text", "text": said}], "stop_reason": "end_turn"})
        events = [
            {"type": "message_start", "message": message},
            {"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}},
            {"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": said}},
            {"type": "content_block_stop", "index": 0},
            {"type": "message_delta", "delta": {"stop_reason": "end_turn", "stop_sequence": None}, "usage": {"output_tokens": 5}},
            {"type": "message_stop"},
        ]
        data = "".join(f"event: {event['type']}\ndata: {json.dumps(event)}\n\n" for event in events).encode()
        self.send(data, "text/event-stream")

    def reply(self, value):
        self.send(json.dumps(value).encode(), "application/json")

    def send(self, data, kind):
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


http.server.ThreadingHTTPServer(("127.0.0.1", 8123), Answer).serve_forever()
