# Design doc: agent operating model

## Intent

This repository should make agent work legible, bounded, and mechanically checkable.

## Repository-local knowledge

Do not rely on chat history for core requirements. Capture stable decisions in:

- product specs;
- design docs;
- ExecPlans;
- harness cases;
- tests.

## Feedback loops

Every meaningful change should improve at least one of:

- product behavior;
- test coverage;
- harness coverage;
- documentation accuracy;
- operational reliability.

## Review heuristic

When an agent makes a surprising change, ask which scaffold element was missing:

- missing spec;
- missing test;
- missing harness case;
- missing boundary rule;
- stale doc;
- ambiguous CLI contract.

Then encode the fix in the repository rather than relying on memory.
