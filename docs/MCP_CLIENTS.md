# Connecting MCP clients to Nuxiva

Nuxiva serves MCP over HTTPS at `https://<host>:8080/mcp` (see [porte-e-https.md](porte-e-https.md)). Every request carries a token in the `Authorization: Bearer` header. Create the token in the admin panel under **Squadra e MCP**; it is shown only once.

Placeholders used below: `<host>` is the Nuxiva address on your network, `<TOKEN>` is the token you created. Never commit a real token or a private hostname.

## Before you start

1. Install the local certificate authority from `http://<host>/nuxiva-ca.crt` on the machine that runs the client, so the client trusts the server certificate.
2. Pick the access level when creating the token:
   - **standard**: music, cameras, widgets, coordination and read-only tools. Sensitive tools are not visible.
   - **full access**: every tool. A sensitive call returns a `_consent` code that you confirm in the **Strumenti MCP** panel within 120 seconds; the client then repeats the call with the same arguments plus `_consent`.
3. Start with a standard token and revoke any token you no longer use.

Keep the token out of shared configuration: prefer the client's secret input or an environment variable where it offers one.

## Claude Desktop

Claude Desktop reaches remote servers through the `mcp-remote` bridge. Edit `claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "nuxiva": {
      "command": "npx",
      "args": [
        "-y",
        "mcp-remote",
        "https://<host>:8080/mcp",
        "--header",
        "Authorization:${NUXIVA_AUTH}"
      ],
      "env": {
        "NUXIVA_AUTH": "Bearer <TOKEN>",
        "NODE_EXTRA_CA_CERTS": "/path/to/nuxiva-ca.crt"
      }
    }
  }
}
```

## Cursor

`.cursor/mcp.json` in the project, or `~/.cursor/mcp.json` for all projects:

```json
{
  "mcpServers": {
    "nuxiva": {
      "url": "https://<host>:8080/mcp",
      "headers": {
        "Authorization": "Bearer ${env:NUXIVA_TOKEN}"
      }
    }
  }
}
```

Export `NUXIVA_TOKEN` in the environment that starts Cursor, and start Cursor with `NODE_EXTRA_CA_CERTS` pointing to `nuxiva-ca.crt`.

## VS Code (Copilot agent mode)

`.vscode/mcp.json`:

```json
{
  "inputs": [
    {
      "type": "promptString",
      "id": "nuxiva-token",
      "description": "Nuxiva MCP token",
      "password": true
    }
  ],
  "servers": {
    "nuxiva": {
      "type": "http",
      "url": "https://<host>:8080/mcp",
      "headers": {
        "Authorization": "Bearer ${input:nuxiva-token}"
      }
    }
  }
}
```

VS Code asks for the token on first start and stores it outside the file.

## Continue

`.continue/mcpServers/nuxiva.yaml`:

```yaml
name: Nuxiva
version: 0.0.1
schema: v1
mcpServers:
  - name: nuxiva
    type: streamable-http
    url: https://<host>:8080/mcp
    requestOptions:
      headers:
        Authorization: Bearer ${{ secrets.NUXIVA_TOKEN }}
```

## Cline

`cline_mcp_settings.json`, opened from the MCP Servers panel:

```json
{
  "mcpServers": {
    "nuxiva": {
      "type": "streamableHttp",
      "url": "https://<host>:8080/mcp",
      "headers": {
        "Authorization": "Bearer <TOKEN>"
      },
      "disabled": false
    }
  }
}
```

Cline stores this file locally in your user profile: keep it out of any repository.

## Verify the connection and the calls

- The client should list the Nuxiva tools, resources (`nuxiva://capabilities`, `nuxiva://team`) and prompts (`panoramica`, `agente`).
- Every call is recorded. Open **Strumenti MCP** in the admin panel, or request the log as an admin: `GET https://<host>:8080/api/mcp/audit`. Check that the token label, tool and outcome match what you did.
- A `401` means the token is missing, wrong or revoked. A blocked client has exceeded the failed-attempt limit; wait and retry with the right token. The limit is 120 requests per minute per token.

Client configuration formats change between versions: if a field is rejected, check the client's own MCP documentation for the current name and keep the `Authorization` header and the URL as above.
