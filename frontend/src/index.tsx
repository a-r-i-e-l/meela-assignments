import { createEffect, createSignal, onCleanup, onMount, Show } from "solid-js";
import { render } from "solid-js/web";
import "./style.css";

const labels = { self: "Myself", couple: "My partner and me" };
type Choice = keyof typeof labels;
type Step = 1 | 2 | 3;
type Draft = { id: string; therapy_for: Choice; help_with: string; step: Step; revision: number };
const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

async function readDraft(response: Response): Promise<Draft> {
  const draft: unknown = await response.json();
  if (
    !draft || typeof draft !== "object" ||
    !("id" in draft) || typeof draft.id !== "string" || !uuid.test(draft.id) ||
    !("step" in draft) || (draft.step !== 1 && draft.step !== 2 && draft.step !== 3) ||
    !("help_with" in draft) || typeof draft.help_with !== "string" ||
    !("revision" in draft) || typeof draft.revision !== "number" ||
    !Number.isSafeInteger(draft.revision) || draft.revision < 0 ||
    !("therapy_for" in draft) ||
    (draft.therapy_for !== "self" && draft.therapy_for !== "couple")
  ) throw new Error("Invalid draft");
  return {
    id: draft.id, therapy_for: draft.therapy_for, help_with: draft.help_with,
    step: draft.step, revision: draft.revision,
  };
}

function warnBeforeLeaving(active: () => boolean) {
  createEffect(() => {
    if (!active()) return;
    const warn = (event: BeforeUnloadEvent) => {
      event.preventDefault();
      event.returnValue = true;
    };
    window.addEventListener("beforeunload", warn);
    onCleanup(() => window.removeEventListener("beforeunload", warn));
  });
}

function Landing() {
  const [saving, setSaving] = createSignal(false);
  const [failed, setFailed] = createSignal(false);

  const [created, setCreated] = createSignal(false);
  warnBeforeLeaving(() => saving() && !created());

  // Back can restore the disabled buttons from the browser's page cache.
  const restore = (event: PageTransitionEvent) => {
    if (event.persisted) {
      setSaving(false);
      setCreated(false);
    }
  };
  window.addEventListener("pageshow", restore);
  onCleanup(() => window.removeEventListener("pageshow", restore));

  async function start(choice: Choice) {
    if (saving()) return;
    setSaving(true);
    setFailed(false);
    try {
      const response = await fetch("/api/intakes", {
        method: "POST",
        redirect: "error",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ therapy_for: choice }),
      });
      if (response.status !== 201) throw new Error();
      const draft = await readDraft(response);
      if (draft.therapy_for !== choice || draft.step !== 2) throw new Error();
      setCreated(true);
      window.location.assign(`/intake/${draft.id}`);
    } catch {
      setCreated(false);
      setFailed(true);
      setSaving(false);
    }
  }

  return (
    <section class="landing">
      <h1>Who is therapy for?</h1>
      {(["self", "couple"] as const).map(choice => (
        <button type="button" disabled={saving()} onClick={event => {
          if (event.detail < 2) void start(choice);
        }}>
          {labels[choice]} <span aria-hidden="true">→</span>
        </button>
      ))}
      <div role="status">
        {saving() && "Saving…"}
        {failed() && "We couldn’t confirm your choice. Please try again."}
      </div>
    </section>
  );
}

function ResumeLink() {
  const link = window.location.origin + window.location.pathname;
  const [message, setMessage] = createSignal("");
  let field!: HTMLInputElement;

  async function copy() {
    try {
      await navigator.clipboard.writeText(link);
      setMessage("Link copied.");
    } catch {
      field.focus();
      field.select();
      setMessage("Copy the selected link manually.");
    }
  }

  return (
    <div class="resume">
      <label for="link">Save this private link to return later.</label>
      <p>Anyone with the link and access to this app can read and edit your answers.</p>
      <div class="actions">
        <input id="link" ref={element => { field = element; }} readOnly value={link} onFocus={() => field.select()} />
        <button type="button" onClick={copy}>Copy link</button>
      </div>
      <div role="status">{message()}</div>
    </div>
  );
}

const headings = {
  1: "Who is therapy for?",
  2: "What would you like help with?",
  3: "What would you like to work on in therapy?",
};

function Editor(props: { initial: Draft }) {
  const [saved, setSaved] = createSignal(props.initial);
  const [edit, setEdit] = createSignal(props.initial);
  const [saving, setSaving] = createSignal(false);
  const [failed, setFailed] = createSignal(false);
  const [conflict, setConflict] = createSignal(false);
  const [exited, setExited] = createSignal(false);
  const [showRequired, setShowRequired] = createSignal(false);
  const step = () => saved().step;
  const dirty = () => saved().therapy_for !== edit().therapy_for || saved().help_with !== edit().help_with;
  const count = () => Array.from(edit().help_with).length;
  const tooLong = () => count() > 500;
  const blank = () => !/\P{White_Space}/u.test(edit().help_with);
  warnBeforeLeaving(() => saving() || dirty() || failed());
  let heading!: HTMLHeadingElement;
  let answer!: HTMLTextAreaElement;

  async function save(destination: Step, exit = false) {
    if (saving() || conflict()) return;
    if (tooLong() || (destination === 3 && blank())) {
      setShowRequired(true);
      answer.focus();
      return;
    }
    const { id, therapy_for, help_with, revision } = edit();
    setSaving(true);
    setFailed(false);
    try {
      const response = await fetch(`/api/intakes/${id}`, {
        method: "PUT",
        redirect: "error",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ therapy_for, help_with, step: destination, revision }),
      });
      if (response.status === 409) {
        setConflict(true);
        return;
      }
      if (response.status !== 204) throw new Error();
      const confirmed = { id, therapy_for, help_with, step: destination, revision: revision + 1 };
      setSaved(confirmed);
      setEdit(confirmed);
      setShowRequired(false);
      setExited(exit);
      heading.focus();
    } catch {
      setFailed(true);
    } finally {
      setSaving(false);
    }
  }

  return (
    <>
      <Show when={!exited()}><p>Question {step()} of 3</p></Show>
      <h1 id="question" ref={element => { heading = element; }} tabIndex={-1}>
        {exited() ? "Your progress is saved." : headings[step()]}
      </h1>
      <Show when={!exited()} fallback={<p>You can close this tab. Your link will reopen question {step()}.</p>}>
        <Show when={step() === 1}>
          <fieldset disabled={saving()} aria-labelledby="question">
            {(["self", "couple"] as const).map(choice => (
              <label>
                <input type="radio" name="therapy" checked={edit().therapy_for === choice}
                  onChange={() => setEdit({ ...edit(), therapy_for: choice })} />
                {labels[choice]}
              </label>
            ))}
          </fieldset>
        </Show>
        <Show when={step() === 2}>
          <p>Therapy for <strong>{labels[edit().therapy_for]}</strong></p>
          <textarea ref={element => { answer = element; }} aria-labelledby="question" aria-describedby="count validation"
            aria-invalid={tooLong() || (showRequired() && blank())}
            rows={5} disabled={saving()} value={edit().help_with}
            onInput={event => {
              setEdit({ ...edit(), help_with: event.currentTarget.value });
              setShowRequired(false);
            }} />
          <div id="count">{count()} / 500 characters</div>
          <div id="validation" role="alert">
            {tooLong() && "Shorten your answer to 500 characters or fewer to save."}
            {showRequired() && blank() && !tooLong() && "Enter more than spaces to continue, or save and exit."}
          </div>
        </Show>
        <Show when={step() === 3}><p>Skill selection is coming soon.</p></Show>
        <div role="status" class="feedback">
          {conflict() ? "The saved draft has changed. Your edits are still here. Open the latest save in a new tab, copy over any changes you want to keep and save them there before closing this tab."
            : saving() ? "Saving…"
            : failed() ? "We couldn’t confirm your save. Your edits are here. Try the same button again."
            : dirty() ? "Unsaved changes" : "Saved"}
        </div>
        <Show when={conflict()} fallback={
          <div class="actions">
            <Show when={step() > 1}>
              <button disabled={saving()} class="secondary" onClick={() => save(step() === 3 ? 2 : 1)}>Back</button>
            </Show>
            <button disabled={saving()} class="secondary" onClick={() => save(step(), true)}>Save and exit</button>
            <Show when={step() < 3}>
              <button disabled={saving()} onClick={() => save(step() === 1 ? 2 : 3)}>Next</button>
            </Show>
          </div>
        }>
          <a href={window.location.pathname} target="_blank" rel="noreferrer">Open latest save in a new tab</a>
        </Show>
        <p class="hint">Back, Next and Save and exit save your progress. Leaving before confirmation may lose changes.</p>
      </Show>
      <ResumeLink />
    </>
  );
}

function Intake(props: { id: string }) {
  const missing = "We couldn’t find this draft. Check your link.";
  const [message, setMessage] = createSignal("Loading…");
  const [initial, setInitial] = createSignal<Draft>();

  onMount(async () => {
    if (!uuid.test(props.id)) {
      setMessage(missing);
      return;
    }
    try {
      const response = await fetch(`/api/intakes/${props.id}`, {
        cache: "no-store", redirect: "error",
      });
      if (response.status === 404) {
        setMessage(missing);
        return;
      }
      if (response.status !== 200) throw new Error();
      const draft = await readDraft(response);
      if (draft.id !== props.id) throw new Error();
      setInitial(draft);
    } catch {
      setMessage("We couldn’t load your draft. Refresh to try again.");
    }
  });

  return (
    <section class="intake">
      <header>Meela</header>
      <div class="panel">
        <Show when={initial()} fallback={<p role="status">{message()}</p>}>
          {draft => <Editor initial={draft()} />}
        </Show>
      </div>
    </section>
  );
}

function App() {
  const path = window.location.pathname;
  return path === "/" ? <Landing /> : <Intake id={path.match(/^\/intake\/([^/]+)$/)?.[1] ?? ""} />;
}

render(App, document.getElementById("root")!);
