# Stage 8 · Local MCP

MCP starts **off**. Right-click → **Extensions & MCP** → **MCP**. Start local MCP explicitly. Use the displayed localhost URL and copy the token to a single trusted local client. The player does not store this credential on disk. Clear the clipboard after pasting. Hiding the token removes it from the drawer. If lost, rotate it and update the client. No client discovery, telemetry or remote hosting occurs.

Each action starts denied. Grant one use or the current session before asking the client to act. An authorization is consumed at dispatch, even if playback is busy. Revoke the action or use Activity → Revoke all access. Activity keeps the most recent 48 authorization events in memory and has a Clear history control. A stopped session cannot accept new actions. Already issued media commands cannot be undone by stopping MCP. Closing the drawer alone keeps the session alive. **Stop MCP** invalidates its grants and requests shutdown of the socket. Restarting or rotating generates a new credential and listener. The token is the client identity. Anyone holding it shares its permissions. Never use it for multiple untrusted clients.

## Client setup

* Streamable HTTP at the exact displayed `http://127.0.0.1:<port>/mcp` URL. Supply `Authorization` with the value `Bearer ` followed by the token. Use the client's secret store. An assistant running on a remote server cannot access this endpoint. No reverse proxy, browser CORS support or firewall changes are needed.
* For local stdio clients, configure the installed executable with `--mcp-stdio`. Provide `OPENPLAYER_MCP_PORT` and `OPENPLAYER_MCP_TOKEN` through the client's process environment. Example for clients that inherit the launcher's private environment, replacing the path with the actual installation directory.

```json
{
  "mcpServers": {
    "openplayer": {
      "command": "C:\\Users\\YOUR_USER\\AppData\\Local\\Programs\\OpenPlayer\\app\\openplayer.exe",
      "args": ["--mcp-stdio"]
    }
  }
}
```

The stdio mode is a newline-delimited adapter to the running authorized player. It never starts the GUI or enables MCP. Supply the current port and token before launching the adapter. Rotate and restart the client if its environment becomes stale. The Rust HTTP bridge is exercised against a live listener. The private Windows executable passed a separate redirected stdio test under Wine with a local HTTP fixture, including notifications and oversized input rejection. Signal handling, redirected handles in the Windows GUI executable and assistant-specific environment configuration require native client testing.

## Scope and implementation

The official Rust SDK `rmcp` parses MCP requests. Hyper provides HTTP/1.1 transport. A stateless request receives one JSON response or HTTP 202 for notifications. Supported methods include initialize, initialized notification, ping, tools/list and tools/call. Supported versions are 2025-03-26, 2025-06-18 and 2025-11-25. No SSE stream, resources or arbitrary commands. The listener binds only ephemeral IPv4 loopback, requires exact Host and a per-session 256-bit random bearer secret, rejects Origin-bearing requests and redirects, accepts POST JSON only, limits payloads to 8 KiB, caps the HTTP buffer at 16 KiB, handles one request per connection and limits admission to 20 per second. Socket I/O is bounded by a three-second deadline. A stalled local client may briefly block another connection.

| Tool | Arguments or response |
| --- | --- |
| playback_status | Pause state, current time, duration, speed and video presence |
| video_info | Pixel dimensions, fps and bit depth |
| pause, resume, next_chapter | No arguments |
| seek, rewind | `seconds` up to 86400 absolute or 600 relative |
| set_speed | `rate` from 0.5 to 2 |
| select_subtitle | `language` in lowercase ISO code form or `off` |
| subtitle_delay | `milliseconds` from −30000 to 30000 |

Unknown arguments are rejected. Playback control uses the room's normal action interception when linked. The tools cannot run programs, read text or paths, access arbitrary player properties, upload data or export files. Additional scopes such as transcript search, profile selection, screenshots and export remain unavailable until each has a scoped approval and review flow.

Run `cargo test --locked -p openplayer --test extensions`. The live loopback test covers wrong credentials, Origin, duplicate Authorization and Host, unsupported encoding, duplicate MIME headers, oversized input, negotiation, tool discovery, denial with zero dispatch, single-use, session access, revocation and shutdown. Verify natively by granting only playback status, denying pause, authorizing one pause, then retrying. Rotate the token and verify the old client can no longer act. Repeat during a synchronized room where only the host may control playback.
