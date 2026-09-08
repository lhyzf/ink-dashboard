#!/usr/bin/env python3
"""Dev server with no-cache headers for Tauri dev mode."""
import http.server
import os

class NoCacheHandler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args, directory=None, **kwargs):
        super().__init__(*args, directory=directory or "src", **kwargs)

    def end_headers(self):
        self.send_header("Cache-Control", "no-cache, no-store, must-revalidate")
        self.send_header("Pragma", "no-cache")
        self.send_header("Expires", "0")
        super().end_headers()

if __name__ == "__main__":
    import sys
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 1420
    os.chdir(os.path.dirname(os.path.abspath(__file__)))
    server = http.server.HTTPServer(("127.0.0.1", port), lambda *a, **kw: NoCacheHandler(*a, directory="src", **kw))
    print(f"Serving src/ on http://127.0.0.1:{port} (no-cache)")
    server.serve_forever()
