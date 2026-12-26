const form = document.getElementById("form");
const input = document.getElementById("url");
const status = document.getElementById("status");
const button = document.getElementById("connect");

function invoke(cmd, args) {
  const core = window.__TAURI__ && window.__TAURI__.core;
  if (!core) {
    return Promise.reject(new Error("Dotnote desktop bridge is unavailable."));
  }
  return core.invoke(cmd, args);
}

function setStatus(message, isError) {
  status.textContent = message || "";
  status.classList.toggle("error", Boolean(isError && message));
}

async function loadState() {
  try {
    const state = await invoke("get_setup_state");
    if (state.saved_url && !input.value) input.value = state.saved_url;
    if (state.notice) setStatus(state.notice, true);
  } catch (err) {
    setStatus(err instanceof Error ? err.message : String(err), true);
  }
}

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  button.disabled = true;
  setStatus("Checking that URL…", false);
  try {
    await invoke("connect_deployment", { url: input.value });
  } catch (err) {
    setStatus(err instanceof Error ? err.message : String(err), true);
    button.disabled = false;
  }
});

loadState();
input.focus();
