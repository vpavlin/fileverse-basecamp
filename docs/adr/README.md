# Architecture decisions

One file per decision: why it was made, what was chosen, what follows from it. A decision
is changed by a new ADR that supersedes it, not by rewriting the old one.

| # | Decision | Status |
|---|---|---|
| [0001](0001-record-decisions.md) | Record architecture decisions as ADRs | accepted |
| [0002](0002-ai-through-intents.md) | AI only through Basecamp intents, provider-neutral (ai-session/1) | accepted |
| [0003](0003-public-cache.md) | A public cache for published documents (logos-pin), gated by keys and LNS names | accepted |
| [0004](0004-agent-review-workflow.md) | Documents written and reviewed by agents and people: revisions + review log, mesh first | proposed |

Template: [template.md](template.md). Earlier decisions are also recorded in
[../TESTING.md](../TESTING.md) (per release) and [../PLAN.md](../PLAN.md).
