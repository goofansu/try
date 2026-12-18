# try

Find, create and jump into project directories. Inspired by [tobi/try](https://github.com/tobi/try).

Supported environment: Fish on Apple Silicon macOS (`aarch64-darwin`).

## Development

```sh
nix develop
just ci
cargo build --release --locked
./target/release/try --help
```

## Fish setup

With `try` on your `PATH`, add this to `~/.config/fish/config.fish`:

```fish
try --init fish | source
```

Set `TRY_PATH` to use a project root other than `~/try`.

Run `try --help` for examples and project naming rules.

## Derived names

When you do not give a name, one is derived from the source.

| Source | Name |
| --- | --- |
| `https://<host>/<user>/<repo>.git` | `<user>-<repo>` |
| `git@<host>:<user>/<repo>.git` | `<user>-<repo>` |
| `https://<host>/<user>/<repo>/pull/<number>` | `<user>-<repo>-pr-<number>` |
| `https://<host>/<group>/<repo>/-/merge_requests/<number>` | `<group>-<repo>-mr-<number>` |
| a path inside a repository | the repository root's directory name |
| any other path | the last component of the path |
