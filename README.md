# aerofab

A [SolidCraft](https://github.com/tangency-labs/solidcraft) plugin for model aircraft parts,
built on [airfoilgeo](https://github.com/jonbitzen/airfoilgeo).

## Airfoil Profile

**Airfoil Profile** (Sketch tab, in the aerofab group; also Model tab > Plugins) draws an airfoil as a new sketch, ready to extrude into a rib or
loft into a wing:

- **Airfoil:** a NACA 4-digit designation, or a Selig or Lednicer `.dat` file from your airfoil
  folder (for example the [UIUC database](https://m-selig.ae.illinois.edu/ads/coord_database.html)).
- **Chord** in mm, and the **trailing edge thickness** you can build, blended into the rear of the
  airfoil (Smooth, over a chosen part of the chord) or over the whole chord (Linear, as
  AeroSandbox does). 0 keeps the airfoil's own trailing edge.
- The airfoil is resampled (cosine spacing) and drawn as one spline within a tolerance (0.01 mm by
  default), with a line across a blunt trailing edge, so the sketch is one closed profile.
- **Plane:** XZ by default (chord along X, thickness up Z: a rib standing on XY), XY or YZ, moved
  by **Offset** along +Y, +Z or +X, such as a rib's spanwise station.

## Install

Download `aerofab.zip` from a release, or build it (below), then in SolidCraft choose
Preferences > Plugins > Install plugin... SolidCraft asks you to approve the **airfoils**
folder: the folder the plugin may read `.dat` files from. The plugin reads nothing else and has no
network access.

## Build

Needs Rust with the `wasm32-unknown-unknown` target, [wasm-tools](https://github.com/bytecodealliance/wasm-tools)
and `zip`; the devcontainer (`.devcontainer/`) has all three.

```bash
cargo test                # the geometry and command sequence, natively
scripts/package.sh        # dist/aerofab/ and dist/aerofab.zip
```

With SolidCraft's command line installed:

```bash
solidcraft-cli plugin check dist/aerofab
solidcraft-cli plugin test dist/aerofab --require-cases
```

`plugin test` runs the cases in `plugin/tests/` on SolidCraft's real host.

## Attribution

`wit/plugin.wit` is part of SolidCraft's plugin interface (MIT OR Apache-2.0). airfoilgeo
includes code derived from AeroSandbox by Peter Sharpe (MIT). See `LICENSE`.
