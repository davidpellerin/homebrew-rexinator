# rexinator

Rebuild [tmuxinator](https://github.com/tmuxinator/tmuxinator)-style YAML
layouts in the Rex terminal. Each window becomes a Rex
window, its panes arranged with tmux's preset layouts, and each pane's
commands are typed into its shell.

## Install

Apple Silicon Macs only.

```sh
brew tap davidpellerin/rexinator
brew trust --formula davidpellerin/rexinator/rexinator
brew install rexinator
```

Or from source: `make install` (installs to `~/.local/bin`).

## Usage

```sh
rexinator project.yml
```

```yaml
name: three
root: ~/src/myproject
pre_window: source .env       # typed into every pane first
startup_window: main          # name or 0-based index
startup_pane: 0

windows:
  - main:
      layout: main-vertical
      panes:
        - editor: nvim
        - git status
        - - cd tests
          - make watch
  - logs: tail -f log/dev.log  # one-pane shorthand
```

Supported layouts: `even-horizontal` (default), `even-vertical`,
`main-vertical`, `main-horizontal`, `tiled`. A window or pane may set its own
`root`. Named panes (`- editor: nvim`) get that name as their Rex label.

More examples are in [`examples/`](examples/) (installed to
`$(brew --prefix)/share/rexinator`).

## Releasing

1. Bump `version` in `Cargo.toml`, run `cargo build` to refresh `Cargo.lock`.
2. Tag and push: `git tag v1.2.3 && git push origin v1.2.3`. The release
   workflow builds the Apple Silicon binary and attaches the tarballs.
3. `make sha`, then update `version`, the URLs and `sha256`s in
   `Formula/rexinator.rb`, and push.
