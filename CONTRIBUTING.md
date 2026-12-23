# Contributing

vinoAuthFace decides who gets to log in, so changes are reviewed more strictly here than in the other vinoPilot apps. Read the [security model](docs/security.md) before changing anything on the authentication path. Report vulnerabilities [privately](SECURITY.md), not in an issue.

## Useful reports

Reports from other IR cameras, distros and lock screens are especially helpful. Please attach the output of `sudo vinoauthface doctor --report`, or `vinoauthface-camera-diag list` if it isn't installed. Don't attach pictures or recordings of your face.

## Development setup

You need Rust, a C compiler and `cmake`. Tests run without a camera, PAM or an NPU.

```bash
cargo test --workspace --locked
```

To try a change on real hardware, run `sudo ./deploy.sh` once, then `sudo ./update.sh` after each code change. Both change your system's login setup, so keep a root shell open in case it breaks. `sudo ./uninstall.sh` removes it, and `--purge` also deletes your face templates.

## Before pushing

```bash
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo deny check
shellcheck -S warning *.sh scripts/*.sh
```

CI also builds the static musl binaries and runs `deploy.sh`, `update.sh` and `uninstall.sh` for real on a throwaway VM.

## Guidelines

- **Scope:** Keep each PR to one concern.
- **Open PRs against this fork:** GitHub may suggest [upstream authFace](https://github.com/pfalkingham/authFace) as the base. Set it to `karanshukla/vinoAuthFace`.
- **The `guard` check will fail:** It fails on purpose for any outside PR that touches more than docs, and only the maintainer can merge past it. You don't need to fix it.
- **Don't run `cargo fmt`:** Upstream isn't formatted with rustfmt, and reformatting its files makes every sync conflict. Match the surrounding style by hand.
- **Fork structure:** Extend upstream's code instead of reshaping it, and keep fork-only behaviour in separate files or functions.
- **Comments:** Prefer extracting, naming, or pinning a rule with a test pair before adding a comment, and cite the governing test. See [docs/comment-style.md](docs/comment-style.md), checked by the Doc Links CI job.
- **Commits:** Use Conventional Commits (`feat:`, `fix:`, `docs:`, etc.).
- **Documentation:** Update `docs/` when user-visible behaviour changes, and keep `README.md` concise.
- **CI actions:** Pin every GitHub Actions `uses:` reference to a full commit SHA with a version comment.
- **Dependency advisories:** Include a written reason beside any advisory ignore in `deny.toml`.

## LLM contributions

LLM contributions are welcome. Please follow these practices:

- **Keep changes small and specific.** One tightly scoped change per PR. Don't lump in multiple fixes unless they depend on each other.
- **Own all your code.** Be ready to explain it, take feedback and make changes.
- **Write simply.** PR descriptions and commit messages should be short and easy to understand. Technical details belong in self-documenting code.
- **Say when you're unsure.** Open a draft PR, and an issue that references it if you want to discuss the approach. Proofs of concept are welcome, but don't expect a quick merge.
- **Ask before introducing anything new.** New standards, architectures, languages and libraries need the maintainer's approval first. Open an issue to discuss them.
- **Refactor safely.** Smaller refactors are welcome if they make the code cleaner and better structured (SOLID principles). Add tests that cover the current behaviour first.
- **Always state your testing hardware and setup:** IR camera model, CPU/NPU, distro, desktop, and which login prompts you tried. If you couldn't test something, say so.

See [docs/architecture.md](docs/architecture.md) for the code layout and [docs/releasing.md](docs/releasing.md) for releases.
