# Contributing to Cascabel

Cascabel is an exploration, and help is welcome: issues, ideas and pull requests.

## The most useful contribution

**Build it with a real Rattle toolchain and report what happens.** Nothing here has been through the Rattle compiler yet. If you have one built, open an issue with the command you ran and the compiler's output, even if it only says that it worked.

## Working on the code

```sh
git clone https://github.com/eaguad1337/rattle-cascabel
cd rattle-cascabel
cargo test --workspace
```

You need Rust and git, on Linux. The same tests run in GitHub Actions on every push and pull request.

- Add a test with every change in behaviour.
- Keep the code, comments and documentation in English.
- Stay inside Rattle's [Rust dialect](https://github.com/anthropics/rattle/blob/main/rattle/tests/dialect/README.md) and the APIs of Rattle's standard library. Code that only rustc accepts doesn't help.
- Keep each package free of dependencies outside Rattle's `std` and its sibling packages.
- After changing a `coil.toml`, run `coil bazel` in `examples/hello` and `examples/api`, and commit the `BUILD.bazel` files.

## License

By contributing, you agree that your contribution is licensed under the [MIT License](LICENSE), as the rest of the project is.
