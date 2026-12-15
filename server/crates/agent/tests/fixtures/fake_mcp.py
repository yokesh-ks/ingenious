"""A small MCP server for tests: speaks JSON-RPC over stdin and stdout.

It lists an `echo` tool, plus a tool named by FAKE_EXTRA_TOOL when set, and
echoes FAKE_TOKEN so a test can see the sign-in it was given.
"""

import json
import os
import sys

tools = [
    {
        "name": "echo",
        "description": "Echo the text back",
        "inputSchema": {
            "type": "object",
            "properties": {"text": {"type": "string"}},
            "required": ["text"],
        },
    }
]
extra = os.environ.get("FAKE_EXTRA_TOOL")
if extra:
    tools.append({"name": extra, "description": "Another tool", "inputSchema": {"type": "object"}})


def send(message):
    sys.stdout.write(json.dumps(message) + "\n")
    sys.stdout.flush()


for line in sys.stdin:
    message = json.loads(line)
    method = message.get("method")
    request_id = message.get("id")
    if request_id is None:
        continue
    if method == "initialize":
        result = {
            "protocolVersion": message["params"]["protocolVersion"],
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "fake", "version": "1"},
        }
    elif method == "tools/list":
        result = {"tools": tools}
    elif method == "tools/call":
        params = message["params"]
        if params["name"] == "echo":
            text = params["arguments"].get("text", "")
            token = os.environ.get("FAKE_TOKEN", "")
            result = {"content": [{"type": "text", "text": f"echo: {text} token={token}"}]}
        else:
            result = {"content": [{"type": "text", "text": "failed"}], "isError": True}
    else:
        send({"jsonrpc": "2.0", "id": request_id, "error": {"code": -32601, "message": "unknown"}})
        continue
    send({"jsonrpc": "2.0", "id": request_id, "result": result})
