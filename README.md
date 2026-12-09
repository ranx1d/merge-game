# Merge Game

An endless merge-2 game for Android and iOS, built with [Bevy](https://bevyengine.org) 0.20.

![CI](https://github.com/ranx1d/merge-game/actions/workflows/ci.yml/badge.svg)

A board-first design: a fixed 7x9 grid, every value readable from shape, size
and luminance alone. This build ships **zero assets** - all items are basic
shapes.

## Scope: core loop (v1)

The first milestone implements the complete playable core loop:

- 7x9 board with cobwebbed lockout cells, unlocked by merging into them
- 3 chains (amber circles, azure squares, jade triangles) with a T1-T15 ladder
- All four generator types - active-energy, dual-output, auto-producer and
  consumable - with charge batches, cooldowns and multiplier modes
- Tap vs. drag input with bounce-backs, the pairwise merge table (merge,
  unlock-merge, swap, move, invalid) and chain ceilings
- Energy tank with passive regen, gem refills and rewarded-video stubs (daily caps)
- Orders dock: 3 active orders plus a hidden buffer, yield-curve payouts,
  session exhaustion drift and relief orders with escalation
- Combo window feedback

### Roadmap

Persistence and offline progression, milestones M1-M6, facility investment,
storage pockets, double bubbles and bonus drops, discovery rewards, season
pass/album/sprint, real IAP and ad SDK integration, audio and haptics.
The economy curves for those systems already live in `src/game/tuning.rs`
and are pinned by unit tests.

## Development

Run the desktop build (development only; the shipping targets are Android and
iOS):

```bash
cargo run
```

Quality gates (run by CI):

```bash
cargo test
cargo clippy --workspace --all-targets --all-features -- -Dwarnings
cargo fmt --all -- --check
```

### Android

Development builds use [cargo-apk](https://github.com/rust-mobile/cargo-apk):

```bash
cd mobile
cargo apk build
```

Store builds (AABs) use [xbuild](https://github.com/NiklasEi/xbuild) through
`mobile/manifest.yaml` and the `release-android-google-play` workflow.

### iOS

Open `mobile/mobile.xcodeproj` in Xcode, select the `mobile` scheme and a
device, then build and run. Or from the command line (simulator):

```bash
cd mobile
make run
```

Store builds go through the `release-ios-testflight` workflow.

## Built on

- [bevy_game_template](https://github.com/NiklasEi/bevy_game_template) project
  structure and mobile CI/CD
- Bevy 0.20, Rust edition 2024
