# ADR 0001 · Resuming an intake without an account

**Status** — Proposed for the local proof of concept.

## Context

A client can pause in the middle of an answer and come back in a different browser on the same computer. The assignment requires server persistence and allows a UUID link. The demo uses fictional answers and assumes one active editor per draft.

## Alternatives

An account could support recovery but would add identity management. A public draft directory would expose every unfinished intake. Timed saves shorten the window of possible data loss but require handling writes that overlap editing and exit.

## Decision

The server generates one random UUIDv4 per intake. A stable link grants read and write access to that draft. Save the complete answers and the explicit step together in file-backed SQLite. A person can revisit an answered question, so the first unanswered field cannot reliably identify their position.

Create the draft on the first choice so a landing page visit leaves no empty record. One SQLite insert stores the choice and step 2 atomically. Disable both choices while waiting and never retry creation automatically. If confirmation is lost after commit, a manual retry can create another draft. We accept that limitation for this demo instead of storing idempotency keys.

The form’s **Back** and **Next** buttons save the destination step. **Save and exit** saves the current step. Wait for server confirmation before leaving. Preserve cleared values. Require complete answers on submission. After submission, reject further edits and return confirmation without answers.

## Local access

The demo has no sign-in. Bind Poem to `127.0.0.1:3005` and keep Vite on loopback because its development proxy also reaches the API. This keeps the default listeners off the local network. Test resume links in a private window on the same computer. Use a narrow browser viewport for mobile layout checks.

Only the local `make drafts` command lists unfinished test links. There is no directory endpoint.

## Consequences

Loopback limits network access. Anyone who can reach the running app and has the link can still read and edit the draft. A client who loses every copy of the link has no self-service recovery. Closing a tab before confirmation can lose recent edits. The interface must explain both limitations. Never include answers in URLs. Keep links and answers out of logs, screenshots and persistent client storage.

## Revisit when

Before handling real client data, reconsider identity verification, access revocation, expiry and retention. If interruptions before explicit saving become central, evaluate autosave with tests for delayed requests, retry and stale responses.
