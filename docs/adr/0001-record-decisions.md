# ADR 0001: Record architecture decisions as ADRs

Status: accepted. Date: 2026-12-03.

## Context
Fileverse for Basecamp has made decisions that outlive the release that introduced them
(provider-neutral AI, the public cache, the Storage 3.1 move). They were recorded only in
release notes (docs/TESTING.md) and specs (docs/PIN-HUB.md), where the "why" is hard to find
later and agents working on the repo can't tell settled questions from open ones.

## Decision
Decisions that shape more than one release get an ADR in `docs/adr/`, numbered, from
[template.md](template.md): context, decision, consequences, alternatives. New ones start as
`proposed` and become `accepted` after review with vpavlin. A changed decision gets a new ADR
that supersedes the old one. Release notes stay in TESTING.md and link the ADR they implement.

## Consequences
One place to look before changing something fundamental. 0002 and 0003 backfill decisions
already in use; earlier history stays in TESTING.md.
