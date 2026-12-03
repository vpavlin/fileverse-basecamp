# ADR 0003: A public cache for published documents (logos-pin)

Status: accepted (core 0.19.0 onwards). Date: 2026-11-26 (recorded 2026-12-03).

## Context
Publish puts a document's encrypted blocks on the publisher's own Storage and IPFS nodes. At
home those are behind NAT, so a link opens only while the publisher's Basecamp is online.

## Decision
A generic hub on the VPS (logos-pin, run by jimmy-crib/vpavlin) keeps copies on its Logos
Storage node. Spec: [../PIN-HUB.md](../PIN-HUB.md).
- Requests travel over Logos Delivery, signed with an ed25519 key per installation (JCS bytes);
  the hub answers with a signed status. Logos Storage only; the hub keeps no IPFS copies.
- Who may pin: an allow-list of keys, or (v1.1) anyone whose LNS name lists the key in its
  `logos-pin.key` entry, with small limits (1 MB per dataset, 50 MB / 100 datasets per name per
  30 days). The network names are read on is a hub setting.
- Readers connect to the hub's Storage node before downloading.
- Since 2026-12-01: Storage 3.1 (libstorage 0.6.0) and Delivery 0.4 on the hub;
  fileverse_core requires storage_module ^3.1.0.

## Consequences
Links open while the publisher is offline, from any network, for 30 days per pin (renewable).
Everyone needs an RLN-capable Delivery node to send a request. Logos accounts (AccountLog) could
later carry per-device keys under an LNS name; not adopted while no Basecamp app holds account
keys and the spec is raw.

## Alternatives
- A public HTTPS gateway on the hub: unnecessary once Storage's connect() makes the hub a source.
- Logos accounts instead of LNS: no scarcity (an account is a free key pair).
