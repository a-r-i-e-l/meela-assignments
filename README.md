# Client intake

This three-question form lets you stop mid-sentence and resume in another browser. The Solid client sends the answers and question number to a Rust API, which saves them together in SQLite.

## Quick start

With the prerequisites below installed, run this from the repository root.

```sh
make demo
```

Open [the demo](http://127.0.0.1:3005/) and use fictional data.

1. Make a first choice to save a draft and open question 2. Type an unfinished answer, choose **Save and exit** and copy the link.
2. Open the link in a private window on the same computer. Check that question 2 shows your first choice and unfinished text. Finish the text and choose **Next**. Select 1–5 skills. Try **Back** and **Next** to check that the selections stay saved.
3. Choose **Submit** to finish. Reopen the link to see confirmation. Submitted answers can no longer be viewed or edited through the app.

Typing alone doesn’t save changes. The form’s **Back** and **Next** buttons save your answers and the destination question. **Save and exit** saves your answers and the current question, even mid-sentence. Wait for confirmation before leaving. Stop the demo with Ctrl+C.

Keep the address private. Anyone with the link and access to the running app can read and edit an unfinished draft. See the [resume decision](docs/adr/0001-resuming-an-intake.md).

<details>
<summary>Screenshots of the first question, save confirmation and skills</summary>

![First question asking who therapy is for, with two choices](docs/screenshots/first-question.png)

![Save confirmation explaining that the private link reopens question 2](docs/screenshots/progress-saved.png)

![Question 3 with six skills, none selected, and Submit disabled](docs/screenshots/skills.png)

</details>

### Prerequisites

- Make, a C compiler and a linker (Xcode Command Line Tools on macOS or `build-essential` on Ubuntu).
- Node.js 24 with npm. If you use nvm, run `nvm install` and `nvm use` at the repository root to use `.nvmrc`.
- Stable Rust with Cargo, rustfmt and Clippy. With rustup, run `rustup toolchain install stable --component rustfmt --component clippy`. If your default differs, use `export RUSTUP_TOOLCHAIN=stable` in the shell running Make or Cargo.

Allow network access for npm and Cargo to download dependencies. Keep loopback port 3005 free for Poem and 5173 for Vite during development.

| Command | What it does |
| --- | --- |
| `make demo` | Runs setup, builds the Solid client and starts Poem on port 3005. |
| `make drafts` | Local developer helper. Lists private links for unfinished test drafts in the configured database. Keep terminal output out of logs and screenshots. |
| `make setup` | Installs frontend dependencies from the lockfile with `npm ci`. |
| `make test` | Runs the Rust tests with isolated databases. |
| `make check` | After setup, runs strict TypeScript, ESLint, the production build, rustfmt, Clippy and Rust tests, as in CI. |

Poem creates and migrates `backend/data.db` on startup without the SQLx CLI. It reads only the tracked public `backend/.env` for dotenv settings. A process variable takes precedence, for example `DATABASE_URL=sqlite://demo.db make demo`. See [database configuration](backend/README.md#database).

### Develop with live reload

Stop the demo and run `make setup` once. Start each command in a separate terminal from the repository root.

1. Run `cd backend && cargo run --locked`. The API works without a production frontend build. Restart this process after Rust changes.
2. Run `npm --prefix frontend run dev`. Open [Vite](http://127.0.0.1:5173/) for live updates. It proxies `/api` to Poem and exits if port 5173 is busy.

---

# Take-home task: Client Onboarding Form

## Background

At Meela, we help match clients to therapists, but first clients need to complete comprehensive intake forms. These
forms are complex with multiple sections and sensitive mental health questions requiring careful UX.

The forms can take some time to get through. The reality is that sometimes life will demand immediate attention from our
users such that they do not complete the form in a single sitting and they would benefit from having a partial form
submission to return to. And that is the crux of this task.

## Objective

Build a _simple_ client intake form system that supports **partial form submission** with the ability to resume later.
Like, really simple. Proof-of-concept level. Visit [our site](https://app.meelahealth.com) and cherry pick a small amount of different questions that make up your form.

**The main goal**: A user should be able to fill out part of a form, and return later to continue
where they left off.

Dos:

1. **Fork our repo!**
2. **Multi-step form** at least 3 questions, at least one of which should be an free text input with appropriate validation.
3. **Save progress** - user can save and exit at any point - this can happen automatically, using a timer, or a button.
   All are fine.
4. **Resume capability** - user can return and continue from where they left off
5. **Please play to your strengths** - if you feel that you are more front-end than backend lean into that and vice versa!
6. **Commit screenshots** - commit some screenshots of how your application looks.

Don'ts:

1. **No auth required** - having a UUID in a URL is super-good enough!
2. **No i18n!** - overkill!

**Time Estimate:** spend _max_ 4-6 hours, please.

If you do not finish in this time, stop! We can talk about what you did manage to accomplish in that time!

## Technology Stack

**Frontend**: Use Solid.js, React, Svelte or Vue, or whichever framework your prefer. We use Solid.js, but its easy to pickup if you know any one of them.

**Backend**: Feel free to use the provided Rust code in the `/backend` directory - or butcher it and take what you need.
We do take into account your prior experience with Rust so if you don't have any: do not worry, we will adapt our
evaluation accordingly.

**Database**: Must use a database, preferably relational. If you pick a NoSql database, please motivate why that made sense for you.

**API**: Prefer simple REST, or pick something else, but then please motivate why that made sense for you.

**Requirements**:

- Frontend must communicate with a backend
- Backend must persist data to a database
  - That means you should **not** save the partial submissions using `localStorage` in the browser!

## Deliverables

1. Make the thing work
2. Tell us how to set it up and run it so we can review it:
   1. Either write a `.txt`/`.md` file that tells us which invocations of `cargo run`, `npm run dev`, `yarn dev`, ... we have to use, or
   2. simply provide a `justfile`/`Makefile` for us.
3. Add some screenshots showcasing the UI
4. Send us a link to your fork on your Github account!

## GO GO GO! 🌶️🌶️🌶️

**Remember**, focus on the core "resume" functionality - that is what we are evaluating. And again, please play to your strengths. If you
feel that you are more front-end than backend lean into that and vice versa. Feel free to leave a little note in your fork about which
one you decided to put more effort into to make it easier for us when reviewing. We look forward to catching up and reviewing your submission!
