# Poem and SQLite

See the [Quick start](../README.md#quick-start) for prerequisites and `make demo`, or [run Poem and Vite separately](../README.md#develop-with-live-reload) for live reload.

To run just the server from this directory, use `cargo run --locked`. The [greeting endpoint](http://127.0.0.1:3005/api/hello/Meela) works without a client build. Serving the client requires an existing `../frontend/dist`.

## Database

SQLx creates the SQLite file if needed and applies embedded migrations on startup. No SQLx CLI or manual database setup is needed.

The process variable `DATABASE_URL` wins. Otherwise the server reads only the tracked public `backend/.env`. Its value and the fallback when the file or key is absent are both `sqlite://data.db`. Relative paths resolve from the server's working directory, so the demo uses `backend/data.db`.

For a separate local database, run `DATABASE_URL=sqlite://scratch.db cargo run --locked` from this directory. Keep secrets out of tracked files.

## Tests

From the repository root, run `make test` for Rust tests using temporary or in-memory databases. Run `make setup` before `make check` for the full suite.
