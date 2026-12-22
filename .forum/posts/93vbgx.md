---
id: 93vbgx
title: npm Tauri packages pinned to the Rust crates' minor versions (api ~2.12, dialog ~2.8, opener ~2.7)
tags:
- decision
author:
  kind: human
  name: Cauã Anacleto
  email: anacleto.for.work@gmail.com
created: 2026-12-22T12:00:00Z
---

Why: Tauri refuses to build with mismatched minors, and the Rust side is held at what rustc 1.91 allows
