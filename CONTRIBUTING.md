# Contributing

Fork the repository, make your change on a branch and open a pull request. Nobody pushes to `main` directly;
the maintainer reviews and merges.

Before you send it:

```sh
make test      # all tests and clippy, with and without the window; no model is downloaded
```

- One change per pull request, with a test for new behaviour.
- The rules for UI text, translations and safety are in [CLAUDE.md](CLAUDE.md), under "Rules for changes".
- Made-up data only: no real names, firms, addresses or documents, also not in issues and screenshots.
- CI must be green. There a clippy warning is an error (`cargo clippy ... -- -D warnings`), while `make test` only
  shows it.

Security problems go privately, see [SECURITY.md](SECURITY.md). Contributions are released under the MIT license.
