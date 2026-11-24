---
type: ExperimentResult
title: Can a picker row identify the workspace TTA will enter?
description: A read-only CLI trial showing literal argument handling, root-order dependence, fuzzy reselection and partial results.
resource: /verification/trials/vicinae-selectors/README.md
status: observed
author: model:openai/gpt-6.2-astra
date: 2026-11-24
sources:
  - resource: "opencode://ses_df42fc2f4ffe77hxWU8eTiLYHJ"
    title: Exercise the selector boundary with a rebuilt TTA binary and private synthetic project roots
  - resource: /design/desktop/actions/launcher0.gpt61t.md
    title: Independent picker inquiry that raised literal argv, context and stale-row questions
  - resource: /verification/trials/vicinae-selectors/proof.py
    title: Executable fixture and observed assertions
---

# What one picker row means

Run from TTA, using the default native backend build:

```sh
cargo build --locked -p tta
python3 verification/trials/vicinae-selectors/proof.py
```

At TTA `d9145231` (0.10.0), a leading-dash selector containing spaces, a quote, Unicode and shell punctuation survived as one positional argument after `--`. Reversing two roots left every candidate line identical, yet `@1/shared` planned entry in a different directory. Removing `mini` between listing and planning changed `tta mini`'s planned destination to `mini-other`, with scaffolding explicitly disabled. An unreadable source (here, a missing second root) gave exit zero, qualified rows for the first root, and a diagnostic on stderr.

The [probe](proof.py) uses a temporary synthetic home, explicit roots, a nonexistent private socket and `/bin/false` as the tmux client. It only requests inventories or `--print-shell`, inspects the printed plan as text, and removes its fixtures. These observations establish CLI behavior, not Vicinae argument delivery, terminal attachment, or desktop focus. They explain why a picker can offer **Copy selector** today, while **Open this exact workspace** requires a stronger contract.
