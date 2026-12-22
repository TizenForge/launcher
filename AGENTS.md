launcher is the Home app of the TV, on the crates of `platform`. The `lib.nativeApp` function of `loader` packages it. [README.md](README.md) describes the build and the use, and [docs/development.md](docs/development.md) describes the source.

While you change code, use `tizenforge run --root . --dev`. It builds with cargo, uses the `loader` and `platform` folders beside this one, and installs and starts the app on the TV. Run `nix flake check` only before a commit.

For performance measurements, build in the shell with `CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1`.

To test a change of `platform` or `loader` that is not pushed, follow [Test a local change](https://github.com/TizenForge/platform#test-a-local-change).
