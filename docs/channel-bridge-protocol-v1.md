# Channel Protocol v1

English · [Português (Brasil)](channel-bridge-protocol-v1.pt-BR.md)

This document specifies the `v1` contract used by the channel runtime.

## Negotiation

- The request can include `x-channel-protocol-version: v1`. The header is recommended.
- Successful responses include `protocol_version: "v1"` in the body.
- A compatibility error returns `error_code: "protocol_version_mismatch"`.

## Error envelope

All transports return a canonical error object.

```json
{
  "error": "human-readable message",
  "error_code": "invalid_request",
  "protocol_version": "v1"
}
```

Valid error codes are `invalid_request`, `auth_error`, `permission_error`, `rate_limited`, `network_error`, `invalid_target`, `provider_error`, and `protocol_version_mismatch`.

## `bridge_http_v1`

This transport serves Signal, iMessage, BlueBubbles, Nostr, Nextcloud Talk, LINE, Zalo, Zalo User, and Tlon. The abbreviated schema lists required fields for each operation.

```json
{
  "family": "bridge_http_v1",
  "protocol_version": "v1",
  "request_headers": {
    "x-channel-protocol-version": "v1"
  },
  "operations": {
    "login": {
      "request": {
        "type": "object",
        "required": ["channel", "account_id"]
      },
      "response": {
        "type": "object",
        "required": ["protocol_version", "status", "message"]
      }
    },
    "logout": {
      "response": {
        "type": "object",
        "required": ["protocol_version", "status", "message"]
      }
    },
    "probe": {
      "response": {
        "type": "object",
        "required": ["protocol_version", "status", "message"]
      }
    },
    "resolve": {
      "request": {
        "type": "object",
        "required": ["channel", "account_id", "target"]
      },
      "response": {
        "type": "object",
        "required": ["protocol_version", "resolved_target"]
      }
    },
    "send": {
      "request": {
        "type": "object",
        "required": ["channel", "account_id", "target", "message"]
      },
      "response": {
        "type": "object",
        "required": ["protocol_version", "message_id"]
      }
    }
  }
}
```

A `send` request can look like this.

```json
{
  "channel": "signal",
  "account_id": "ops",
  "target": "@oncall",
  "message": "bridge smoke ok"
}
```

## `webhook_http_v1`

This transport serves Google Chat, Feishu, Microsoft Teams, Mattermost, and Synology Chat. The runtime validates these credential fields.

```json
{
  "webhook_url": "https://provider.example/webhook/..."
}
```

Supported operations are `login`, `logout`, `probe`, `resolve`, `send`, and `status`.

- `probe` requests the configured webhook and validates its HTTP response.
- `resolve` returns the supplied target when the provider has no lookup.
- `send` requires plain text.

## `irc_tcp_v1`

This transport serves IRC. The runtime validates the following credentials.

```json
{
  "server": "irc.example.net",
  "port": 6667,
  "nick": "mlx-pilot",
  "username": "mlx-pilot",
  "password": "optional"
}
```

| Operation | Behavior |
| --- | --- |
| `login` | Opens the socket and initializes the account's IRC session. |
| `logout` | Sends `QUIT`. |
| `probe` | Validates the socket and handshake. |
| `resolve` | Normalizes a `#channel` or nickname. |
| `send` | Sends `PRIVMSG`. |
| `status` | Reads the stored account health. |

## `matrix_http_v1`

This transport serves Matrix. The runtime validates the following credentials.

```json
{
  "homeserver": "https://matrix.example",
  "token": "syt_xxx"
}
```

Supported operations are `login`, `logout`, `probe`, `resolve`, `send`, and `status`.

## Bridge channel compatibility mapping

| Channel | Capabilities | Target normalization |
| --- | --- | --- |
| signal | `probe`, `resolve`, `send` | `@user` or the target returned by the bridge |
| imessage | `probe`, `resolve`, `send` | Handle or room ID returned by the bridge |
| bluebubbles | `probe`, `resolve`, `send`, `media` | Canonical chat GUID |
| nostr | `probe`, `resolve`, `send` | npub, nprofile, or event target |
| nextcloud-talk | `probe`, `resolve`, `send` | Room token |
| line | `probe`, `resolve`, `send` | User or group ID |
| zalo | `probe`, `resolve`, `send` | User or thread ID |
| zalouser | `probe`, `resolve`, `send` | User or thread ID |
| tlon | `probe`, `resolve`, `send` | Bridge-defined ID |

## Invalid payloads

`upsert-account` validates the account before persisting it. These missing fields return `invalid_request`.

- `base_url` for `bridge_http_v1`
- `webhook_url` for `webhook_http_v1`
- `homeserver` or `token` for `matrix_http_v1`
- `server` or `nick` for `irc_tcp_v1`
