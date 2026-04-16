# Changelog

## 0.3.0

### Added
- Native Windows support with named-pipe IPC, Windows-compatible daemon startup, and Windows `run` behavior.
- Global `--op-path` flag to override the configured 1Password CLI binary per invocation.

### Changed
- Unix runtime artifacts now default to a per-user runtime/cache directory instead of shared `/tmp` paths.
- Secret payload logging is disabled by default in standard builds; raw payload logging now requires a debug build with the explicit `unsafe-debug-secrets` cargo feature.

### Fixed
- Daemon request logs no longer write secret payloads by default.
- Daemon pid/log/runtime artifacts are created with private per-user defaults.
- `op-cache run` redacts secret references from resolution errors.

## 0.2.0

### Added
- `--account` flag on `read` and `run` subcommands to target a specific 1Password account.
- Ambient `OP_ACCOUNT` environment variable is now included in cache key computation, preventing cross-account cache collisions.

### Fixed
- Cache entries are now partitioned by effective account (explicit `--account` or `OP_ACCOUNT` env var), fixing a bug where the same reference on different accounts could return a stale secret from the wrong account.

## 0.1.0

- Initial release: daemon-based caching proxy for `op read`, with `read`, `run`, `status`, `stats`, `clear`, and `stop` subcommands.
