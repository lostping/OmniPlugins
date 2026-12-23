# Contributing

Bug reports, ideas and pull requests are welcome. For larger changes please open an issue
first. Report security problems privately, see [SECURITY.md](SECURITY.md).

## Building and testing

You need Rust (see `rust-version` in [Cargo.toml](Cargo.toml) for the minimum version); on
Windows also the Visual Studio Build Tools with the Windows SDK.

```sh
cargo fmt --all
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

CI runs the same on Linux, Windows and macOS. More about packages:
[docs/installation.md](docs/installation.md).

The pages in `docs/scenarios/` are generated: change `tests/scenarios/*.toml`, run
`cargo run -p xtask -- scenarios run <check>` and `cargo run -p xtask -- scenarios docs`.

## Releasing (maintainers)

1. Set the version in `Cargo.toml`, update `Cargo.lock` (`cargo check`), the `version` scenario
   in `tests/scenarios/common.toml` and [CHANGELOG.md](CHANGELOG.md).
2. Push the tag: `git tag v1.2.3 && git push origin v1.2.3`.
3. GitHub Actions builds all packages and creates a draft release. Check and publish it.

The images in `packaging/build-linux.sh`, the Rust version in `release.yml` and `cargo-deny` in
`ci.yml` are pinned and not updated by Dependabot; raise them by hand from time to time.

## License

Contributions are licensed under GPL-3.0-or-later like the project.
