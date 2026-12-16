# NOTICE

Momo is a fork of **Ayaka**, a cross-platform visual novel runtime and GUI.

- Upstream: https://github.com/Uni-Gal/Ayaka
- Upstream licence: MIT
- Upstream copyright: Copyright (c) 2022-2024 Berrysoft and Ayaka contributors
- Fork: Momo, Copyright (c) 2026 Night Hunter Media

The MIT licence text in `LICENSE` is unchanged and covers the derived work. The
original copyright notice above is retained as the licence requires.

## What the fork changes

- Product name, identifier, icons and window configuration (`Momo`, 1920x1080).
- Brand: plum / cream / peach palette, Poppins, the peach-bubble mark.
- Adds a chat-sim layer: threads, affection levels, media manifests, roster
  records, pending invitations.
- Adds an app shell in Vue: nav rail, feed, messages, roster, saved gallery,
  media viewers.
- Adds an MCP server so an agent can drive and inspect a running game.
- Adds the studio's chat-sim content pipeline as engine tooling: validators,
  asset builders and a QA harness.

## What the fork keeps

The Rust runtime, the YAML config format, the `paras/` script model, the WASM
plugin system, CLDR i18n, `ayaka-check`, and the LaTeX exporter. These are
Ayaka's work and remain under Ayaka's MIT terms. Files derived from them keep
their original headers.
