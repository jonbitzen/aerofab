aerofab is a SolidCraft plugin for model aircraft parts, built on the airfoilgeo crate
(https://github.com/jonbitzen/airfoilgeo).

## Goals

Turn airfoil geometry into SolidCraft parts for building flying model airplanes: first an
airfoil profile sketch, later ribs (spar and stringer cutouts, lightening holes) and lofted wings.
Airfoil maths belongs in airfoilgeo; this repository holds what is specific to SolidCraft.

## License and Attribution

MIT, as airfoilgeo. Credit SolidCraft (MIT OR Apache-2.0) for wit/plugin.wit and AeroSandbox
(through airfoilgeo) as LICENSE does.

When studying other software for algorithms, only read source code whose license is compatible
with this project's MIT license (for example MIT, BSD, Apache-2.0 or public domain), and credit
its authors as above. Do not read the source of copyleft-licensed software such as XFOIL (GPL);
use its published documentation and papers instead, and implement methods from those descriptions
in our own code. Note in the source where each ported or adapted algorithm came from.

## Plugin Design

- The plugin is a WebAssembly component for SolidCraft's plugin interface (craft:plugin@0.2.0,
  world command-plugin), built for wasm32-unknown-unknown and wrapped with `wasm-tools component new`.
  wit/plugin.wit keeps only the interfaces we use, copied unchanged from SolidCraft.
- Each entry is plain Rust behind the `Host` trait (src/profile.rs), so its geometry and command
  sequence are tested natively with a fake host; src/lib.rs only connects it to the interface.
- Entries call ordinary SolidCraft commands listed in plugin/plugin.json's runtime.commands. Prove a
  new command sequence with `solidcraft-cli run` before writing it into the plugin.
- The plugin is usable equally by people and AI agents: its dialog fields have titles and
  descriptions, its errors name the field and say what is wrong, and an entry's reply reports
  what it made (names and measured values) so a caller can check it.
- Files are read only through install-time grants (the "airfoils" folder); no network.

## Development Environment

The project builds with a stable Rust toolchain plus the wasm32-unknown-unknown target,
wasm-tools and zip, installed locally or in the devcontainer (`.devcontainer/`, an Ubuntu 24.04
Dockerfile). It is not required.

- `cargo test` runs the native tests; `scripts/package.sh` builds dist/aerofab/ and dist/aerofab.zip.
- **Maintainer's setup (for Claude Code):** Rust is not installed on the host. Claude Code runs
  builds in the devcontainer with `docker exec` when VS Code has it open, or otherwise with
  `docker run` on the image built from `.devcontainer/`. It does not install Rust on the host.
- SolidCraft's command line (`solidcraft-cli`) is installed on the host. Run
  `solidcraft-cli plugin check dist/aerofab` and `solidcraft-cli plugin test dist/aerofab --require-cases`
  there after packaging; plugin/tests/*.json are the host test cases.
- Test runs that install the plugin use a scratch `--plugins-dir`, never the desktop app's
  plugins folder.
