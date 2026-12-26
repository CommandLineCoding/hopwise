# Contributing to Hopwise

Thanks for your interest in Hopwise. It is a small project: a simulation engine in Rust, and a web app in Svelte that runs it in the browser. You do not need to know both. Most changes touch one side.

Ways to help:

- Fix a bug or build a feature from the [issue tracker](https://github.com/CommandLineCoding/hopwise/issues).
- Add a lab for the [library](labs/community/README.md).
- Improve the guide, the docs or the README.
- Try Hopwise on your own browser and [report what breaks](https://github.com/CommandLineCoding/hopwise/issues/new/choose).

## Find something to work on

- New here? Look for the [`good first issue`](https://github.com/CommandLineCoding/hopwise/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) label. These are small and say which files to look at.
- Have done a few changes? Try [`help wanted`](https://github.com/CommandLineCoding/hopwise/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22).
- Want to build something large, such as a new protocol? Open an issue first and describe the approach, so the work is not wasted.

Labels say where the work is: `area: engine`, `area: web`, `area: labs`, `area: docs` and `area: infra`.

To claim an issue, comment on it and a maintainer will assign it to you. If there is no activity for two weeks, it may go to someone else. Please work on one issue at a time until your first pull request is merged.

## Set up

You need Git, Rust (through [rustup](https://rustup.rs)), Node 22 and pnpm.

```sh
git clone https://github.com/<you>/hopwise.git
cd hopwise
cargo install wasm-bindgen-cli --version 0.2.120 --locked   # once
./scripts/build-wasm.sh                                      # builds the engine into web/src/engine
cd web
pnpm install
pnpm dev                                                     # http://localhost:5173
```

The version of `wasm-bindgen-cli` has to match the `wasm-bindgen` crate in `engine-wasm/Cargo.toml`. When you change anything under `engine/` or `engine-wasm/`, run `./scripts/build-wasm.sh` again before you test in the browser. `wasm-opt` from binaryen is optional and only makes release builds smaller.

## Where things live

| Path | What is there |
| --- | --- |
| `engine/src/` | Devices (`pc.rs`, `router.rs`, `switch.rs` and others), the event queue and the network in `network.rs`, and the JSON command set in `api/command.rs`. |
| `engine/tests/` | One test file for each area, such as `ospf.rs` or `vlan.rs`. They drive the engine with JSON commands. This is the easiest place to start. |
| `engine-wasm/` | The WebAssembly wrapper. It should stay thin. |
| `web/src/lib/` | The lab model, file format, share links, guide text, library and the stores that the panels read. |
| `web/src/components/` | Svelte components for the workspace. |
| `web/src/pages/` | The information pages, the guide and the library. |
| `labs/prebuilt/` | Labs that ship with the site. A lab here also needs an entry in `web/src/lib/library-catalog.ts`. |
| `docs/` | Architecture, the lab file format and the engine commands. |

## Before you open a pull request

Run the same checks as CI:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd web && pnpm check && pnpm test && pnpm build && pnpm size
```

Then:

- Add a test for a bug you fix. The test should fail without the fix and pass with it.
- `pnpm e2e` runs the browser tests in `web/e2e` against the built site (run `pnpm build` first, and set `HOPWISE_CHROMIUM` to a browser you already have if you do not want Playwright to download one).
- Try the change in a real browser. A passing unit test does not show that the page works.
- If behaviour changes, update the guide (`web/src/lib/guide.ts` and the chapters in `web/src/lib/guide/`), the feature list (`web/src/lib/features.ts`) and the README in the same change.
- Old `.clc` files and old share links must still open. If the file format has to change, say so in the pull request and read [docs/LAB_FORMAT.md](docs/LAB_FORMAT.md) first.

## Style

- Commits follow [Conventional Commits](https://www.conventionalcommits.org): `fix(web): ...`, `feat(engine): ...`, `docs: ...`. Keep each commit to one logical change.
- Rust is formatted with `cargo fmt` and has no clippy warnings.
- Web code is TypeScript with Svelte 5 runes. Use `class={[...]}` and not the `class:` directive. Do not use `{@const}`; compute a `$derived` value instead. Do not add a dependency without a reason.
- The look is light and plain: straight lines, Inter and JetBrains Mono, and the colours and spacing in `web/src/styles/tokens.css`. No gradients, glows or marketing lines. Spacing is on an 8 px grid. Text and controls must meet WCAG AA contrast.
- Write interface text and docs in plain words. Use sentence-case headings, straight quotes and no em dashes. Do not describe a feature that does not exist.

## Pull requests

1. Fork the repository and make a branch from `main`.
2. Make your change and run the checks above.
3. Push to your fork and open a pull request to `main`. The template lists what to include.
4. CI has to pass. A maintainer will review it, and may ask for changes.

## Adding a lab

Read [labs/community/README.md](labs/community/README.md). A lab is a `.clc` file and one entry in `labs.toml`. The tests open every lab and check the entries.

## Reporting a security problem

Do not open a public issue. See [SECURITY.md](SECURITY.md).

By contributing, you agree that your work is released under the [MIT license](LICENSE).
