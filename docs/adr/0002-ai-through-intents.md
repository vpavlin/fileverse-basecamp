# ADR 0002: AI only through Basecamp intents, provider-neutral

Status: accepted (implemented in core 0.18.0, view 0.22.0). Date: 2026-11-25 (recorded 2026-12-03).

## Context
Fileverse offers Write with AI and an AI chat. It must never talk to a model itself (the user
picks the model and sees what is sent), and must not depend on one AI app: anything can offer
Basecamp's `ai.*` intents (AI Gateway, Shrooms Agents). Basecamp confirms every intent request,
and has no follow-up intents bound to a session, so a chat of many messages cannot be one
intent per message without a dialog each time.

## Decision
- Write with AI: one `ai.ask` intent per action.
- AI chat: one `ai.session` intent (the user allows the chat once). Its answer names the module
  that runs the session (`provider`) and the contract (`api: "ai-session/1"`, see
  ai-gateway-basecamp docs/ai-session-contract.md). fileverse_core sends every turn to that
  module by name (sessionChat, job, jobDelta, cancel, closeSession); it declares no AI module.
- An unknown `api` falls back to one `ai.chat` request per message; no `provider` (AI Gateway
  before 0.1.13) means `ai_gateway_core` with ai-session/1.
- Edits come back as structured JSON (reply + edits with find/replace/why) and are applied
  only when the user presses Apply.

## Consequences
Any provider implementing ai-session/1 works without a Fileverse release. Calling an
undeclared module works on Basecamp 0.3.2 (verified with ai_gateway_core). The final answer is
always `job().text`; streamed text is display only.

## Alternatives
- Depend on ai_gateway_core directly: ties Fileverse to one provider.
- One intent per message: a confirmation dialog per message.
