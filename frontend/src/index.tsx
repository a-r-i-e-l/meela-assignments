import { createSignal, onMount, Show } from "solid-js";
import { render } from "solid-js/web";

function App() {
  const [message, setMessage] = createSignal("Loading greeting…");
  const [failed, setFailed] = createSignal(false);

  onMount(async () => {
    try {
      const response = await fetch("/api/hello/Meela");
      if (!response.ok) throw new Error();
      const data: unknown = await response.json();
      if (
        !data ||
        typeof data !== "object" ||
        !("hello" in data) ||
        typeof data.hello !== "string"
      ) {
        throw new Error("Invalid greeting");
      }
      setMessage(data.hello);
    } catch {
      setFailed(true);
    }
  });

  return (
    <>
      <h1>Client intake</h1>
      <Show
        when={!failed()}
        fallback={<p role="alert">Could not load the greeting. Reload to try again.</p>}
      >
        <p role="status">{message()}</p>
      </Show>
    </>
  );
}

render(App, document.getElementById("root")!);
