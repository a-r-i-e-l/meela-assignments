# Client intake checklist

- [x] **T00 · Run and verify the project from a fresh clone**
  - **Definition.** A reviewer can run the client and API with `make demo` and reproduce CI locally.
  - **Scope.** Connect Solid, strict TypeScript and Vite to Poem and SQLite. Preserve the starter assignment and tracked `backend/.env` unchanged. Load only that dotenv file, with process variables taking precedence. Include setup instructions and lockfiles.
  - **Acceptance.** Poem serves the client and API on `127.0.0.1:3005`. Vite proxies the API from loopback. Startup creates and migrates SQLite without a pre-existing database or SQLx CLI. Internal database failures return generic JSON with HTTP 500.
  - **Acceptance.** Use Node 24 from `.nvmrc`. `make test` runs Rust tests. After `make setup`, `make check` runs TypeScript, ESLint on TS and TSX with zero warnings, the production build, rustfmt, Clippy and tests. CI runs setup and checks for PRs targeting `master` and pushes to `master`.
  - **Tests.** Automate the greeting with bound input, database creation and reopening, migrations, error redaction, deep links, valid and missing assets, API 404 and method 405. Verify both listeners, browser connectivity, isolated configuration, Git ignores and a clean clone. Confirm the PR check before merge and the push check afterwards.

- [x] **T01 · Start and reopen an intake**
  - **Definition.** Choosing who therapy is for creates a draft that can be reopened by link.
  - **Scope.** Offer “Myself” and “My partner and me”. Store the first answer and destination step together. Generate a UUIDv4 on the server and use a stable `/intake/{uuid}` URL.
  - **Acceptance.** Visiting the landing page creates nothing. A single choice opens question 2. Refreshing or revisiting the link loads the same draft. An unknown ID never starts a replacement. Only the local developer command lists test links.
  - **Tests.** Cover creation, invalid choices, loading, unknown IDs and isolation between drafts with temporary SQLite. Double-click and refresh in a browser. Verify that `make drafts` excludes completed intakes and never prints answers.

- [x] **T02 · Save unfinished answers and resume at the same question**
  - **Definition.** A client can stop mid-sentence and continue in a different browser.
  - **Scope.** Ask “What would you like help with?” with a 500-character counter. Save the full set of answers with the destination step on Back or Next and the current step on Save and exit. Show Unsaved changes, Saving…, Saved or a retry message. Offer a copyable, selectable resume link. Explain how to keep the link private and use it to return later.
  - **Acceptance.** Preserve empty values, spaces, line breaks and unfinished text. Confirm a write before changing screens. Block duplicate saves. Keep edits on failure and allow retry. A copied link opens the latest committed version of the draft.
  - **Tests.** Round-trip apostrophes, Unicode, literal markup and cleared text through the API. Save a partial sentence, close the tab, restart the API and open the link privately. Verify the exact sentence, question number and earlier choice.

- [x] **T03 · Validate and submit the completed intake**
  - **Definition.** Only complete answers can be submitted. A finished intake cannot be reopened for editing.
  - **Scope.** Ask “What would you like to work on in therapy?” Choose 1–5 from acceptance, anxiety management, setting boundaries, self-esteem, communication and finding balance. Validate on the server. Complete the intake in one conditional write.
  - **Acceptance.** Incomplete answers can be saved. Moving past question 2 and finishing require nonblank text. At five choices the remaining unchecked options are disabled. Completed links show confirmation without answers.
  - **Tests.** Cover 500 and 501 Unicode code points, whitespace-only text, zero and six selections on submission, duplicate or unknown values, invalid steps, repeat submission and a late draft save. Rejected writes must preserve prior data.

- [ ] **T04 · Verify recovery and accessible navigation**
  - **Definition.** A client can recover from a failed save and complete the form by keyboard or on a phone.
  - **Scope.** Apply Meela’s pink header, burgundy background, white panel and yellow actions. Use native controls, visible focus, a step count, readable selected labels and announced save feedback.
  - **Acceptance.** Save and exit works with incomplete answers. A missing link and a temporary load failure have distinct messages. The link can be selected if clipboard access fails. Navigation never covers the answers.
  - **Tests.** Stop the API during a save, confirm the edits remain visible, restart and retry. With all three questions answered, go back to question 2, save and reopen there. Clear the text and save again. Verify the empty text and retained skills. Repeat by keyboard and at phone width.

- [ ] **T05 · Verify the reviewer experience**
  - **Definition.** Someone with only the fork and its README can run the demo and reproduce save and resume.
  - **Scope.** Verify prerequisites, commands and the resume example. Add screenshots from this implementation using fictional data. Preserve the original brief and link the [resume decision](docs/adr/0001-resuming-an-intake.md).
  - **Acceptance.** A fresh clone works without copied dependencies, database, build output, local configuration or an AI assistant. The README states when progress is saved and who can use a link.
  - **Tests.** Follow only the README from a separate clone. Run `make demo`, repeat the private-window recovery, submit and reopen. Run `make check`. Confirm CI on the final PR and inspect tracked files for secrets, private links and database contents.

## Known limitations

- **Draft creation payload (T01).** The API also accepts a single-element
  JSON array containing a valid choice. The stored value is still validated.
  We accept this for the local demo to keep deserialization simple.
  Revisit if external clients depend on a strict JSON contract.
- **Lost submission confirmation (T03).** A request may commit before the
  connection drops. Open the link in a new tab to check for confirmation
  while keeping local edits available. The server rejects repeat submissions.
