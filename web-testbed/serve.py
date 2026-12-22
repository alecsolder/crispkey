#!/usr/bin/env python3
"""Zero-dependency HTTP server with proper application/wasm MIME type for iPhone Safari testing."""
import http.server
import os
import socketserver
import sys

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8787
WEB_DIR = os.path.dirname(os.path.abspath(__file__))

class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=WEB_DIR, **kwargs)

Handler.extensions_map[".wasm"] = "application/wasm"

class ReusableTCPServer(socketserver.TCPServer):
    allow_reuse_address = True

with ReusableTCPServer(("0.0.0.0", PORT), Handler) as httpd:
    print(f"CrispKey iPhone WASM Touch Testbed serving on http://0.0.0.0:{PORT}")
    httpd.serve_forever()
