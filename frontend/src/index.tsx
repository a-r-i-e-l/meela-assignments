import { createSignal, onCleanup, onMount, Show } from "solid-js";
import { render } from "solid-js/web";
import "./style.css";

const labels = { self: "Myself", couple: "My partner and me" };
type Choice = keyof typeof labels;
const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

async function readDraft(response: Response) {
  const draft: unknown = await response.json();
  if (
    !draft || typeof draft !== "object" ||
    !("id" in draft) || typeof draft.id !== "string" || !uuid.test(draft.id) ||
    !("step" in draft) || draft.step !== 2 ||
    !("therapy_for" in draft) ||
    (draft.therapy_for !== "self" && draft.therapy_for !== "couple")
  ) throw new Error("Invalid draft");
  return { id: draft.id, choice: draft.therapy_for as Choice };
}

function Landing() {
  const [saving, setSaving] = createSignal(false);
  const [failed, setFailed] = createSignal(false);

  // Back can restore the disabled buttons from the browser's page cache.
  const restore = (event: PageTransitionEvent) => {
    if (event.persisted) setSaving(false);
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
      if (draft.choice !== choice) throw new Error();
      window.location.assign(`/intake/${draft.id}`);
    } catch {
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

function Intake(props: { id: string }) {
  const missing = "We couldn’t find this draft. Check your link.";
  const [message, setMessage] = createSignal("Loading…");
  const [choice, setChoice] = createSignal<Choice>();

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
      setChoice(draft.choice);
    } catch {
      setMessage("We couldn’t load your draft. Refresh to try again.");
    }
  });

  return (
    <section class="intake">
      <header>Meela</header>
      <div class="panel">
        <Show when={choice()} fallback={<p role="status">{message()}</p>}>
          {value => <>
            <p>Question 2 of 3</p>
            <h1>What would you like help with?</h1>
            <p>Therapy for <strong>{labels[value()]}</strong></p>
          </>}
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
