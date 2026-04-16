# op-cache

A fast caching proxy for 1Password CLI `op read` commands.

This project started as a fork of [SamSaffron/op-cache](https://github.com/SamSaffron/op-cache). Thanks to Sam Saffron for the original project and the foundation for this fork.

## Why?

`op read` is slow (~200-500ms) because it needs to communicate with the 1Password desktop app. If you're reading the same secret multiple times (e.g., in scripts), this adds up.

`op-cache` maintains a local daemon that caches secrets in memory, reducing repeated reads to ~1-2ms.

## Installation

```bash
cargo install --path .
```

Or build manually:

```bash
cargo build --release
# Binary at target/release/op-cache
```

On Windows, build natively from PowerShell or `cmd`:

```powershell
cargo build --release
# Binary at target\release\op-cache.exe
```

From WSL, cross-compile a Windows executable with:

```bash
cargo build --target x86_64-pc-windows-gnu --release
# Binary at target/x86_64-pc-windows-gnu/release/op-cache.exe
```

## Usage

```bash
# Read a secret (auto-starts daemon if needed)
op-cache read op://vault/item/field

# Override the op CLI path for a single invocation
op-cache --op-path /usr/local/bin/op read op://vault/item/field

# Check daemon status
op-cache status

# View cache statistics
op-cache stats

# Clear the cache
op-cache clear

# Stop the daemon
op-cache stop
```

### Running Commands with Secrets

`op-cache run` scans your environment for variables with `op://` values, resolves them all concurrently through the cache, then runs your command with the resolved environment. On Unix it replaces the current process via `exec`; on Windows it launches the command and returns its exit code. If any resolution fails, the command is aborted.

```bash
# Run a command with secrets in env vars
export DATABASE_URL="op://Private/DB/url"
export API_KEY="op://Private/API/token"
op-cache run -- ./my-app

# Works with any command
op-cache run -- env | grep SECRET
op-cache run -- docker compose up
```

The `--op-path` flag overrides the configured `op_path` for that invocation only.

### Example

```bash
$ op-cache read op://Private/API/token
sk-abc123...

$ op-cache stats
Cache Statistics:
  Entries: 1
  Hits:    0
  Misses:  1
  Hit Rate: 0.0%

$ op-cache read op://Private/API/token  # Cache hit - fast!
sk-abc123...

$ op-cache stats
Cache Statistics:
  Entries: 1
  Hits:    1
  Misses:  1
  Hit Rate: 50.0%
```

## How It Works

```
┌─────────────┐                      ┌─────────────┐
│  op-cache   │◄── Local IPC ──────►│   Daemon    │
│  (client)   │  socket / pipe name │  (cache)    │
└──────┬──────┘                      └─────────────┘
       │
       │ cache miss
       ▼
┌─────────────┐
│   op read   │
└─────────────┘
```

1. Client checks daemon cache for the secret
2. On cache hit: return immediately (~1-2ms)
3. On cache miss: client runs `op read`, stores result in cache, returns value
4. Daemon is auto-started on first use

The client (not the daemon) executes `op read`. This ensures proper access to your desktop session and 1Password app integration.

## Configuration

Config file: standard per-user config directory.

Typical Linux path: `~/.config/op-cache/config.yaml`

```yaml
socket_path: /run/user/$UID/op-cache/op-cache.sock  # Example on Linux; on Windows use a named pipe path like \\.\pipe\op-cache-...
ttl_seconds: 86400      # Cache TTL (default: 24 hours)
max_entries: 1000       # Max cached secrets
op_path: op             # Path to op CLI
op_timeout_seconds: 30  # Timeout for op commands
```

All settings are optional - sensible defaults are used. When both are set, `--op-path` takes precedence over the config file.

## Performance

| Operation | Latency |
|-----------|---------|
| Cache hit | ~1-2ms |
| Cache miss | ~200-500ms (op read time) |
| Cold start | ~50ms (daemon spawn) |

## Security Notes

- Secrets are cached in memory only (never written to disk)
- Unix defaults use a per-user runtime/cache directory with private socket, pid, and log files; Windows uses an application-specific local named pipe plus per-user runtime files
- Daemon logs do not include secret payloads by default. Full payload logging is only available in debug builds with the explicit `unsafe-debug-secrets` cargo feature.
- TTL ensures secrets expire (default 24 hours)
- `op-cache clear` immediately purges all cached secrets
- Daemon stops cleanly on `op-cache stop` or system shutdown

## License

MIT

This fork is based on [SamSaffron/op-cache](https://github.com/SamSaffron/op-cache). Thanks to Sam Saffron for the original upstream project.
