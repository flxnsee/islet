"use strict";

const $ = selector => document.querySelector(selector);
const send = (type, fields = {}) => window.ipc.postMessage(JSON.stringify({ type, ...fields }));
const sheet = $(".window");
const folder = $("#folder");
const stopDialog = $("#stop");
const music = $("#music");
let defaultFolder;
let current = "welcome";
let cancelling = false;

function placeDivider() {
  sheet.style.setProperty("--tear", $("#" + current + " footer").offsetTop + "px");
}
new ResizeObserver(placeDivider).observe(sheet);

$(".titlebar").onmousedown = event => {
  if (event.button === 0 && !event.target.closest("button")) send("drag");
};
function appearance(night) {
  document.documentElement.classList.toggle("night", night);
  const button = $("#appearance");
  button.title = night ? "Switch to light mode" : "Switch to dark mode";
  button.setAttribute("aria-label", button.title);
}
appearance(matchMedia("(prefers-color-scheme: dark)").matches);
$("#appearance").onclick = () => appearance(!document.documentElement.classList.contains("night"));
music.onclick = () => {
  const playing = music.getAttribute("aria-pressed") !== "true";
  music.setAttribute("aria-pressed", String(playing));
  music.title = playing ? "Pause the animation" : "Play the animation";
};
document.oncontextmenu = event => event.preventDefault();

function show(view) {
  if (stopDialog.open) stopDialog.close("continue");
  $("#" + current).hidden = true;
  current = view;
  $("#" + view).hidden = false;
  music.hidden = view === "installing" || view === "done";
  $(".activity").hidden = !music.hidden;
  $(".activity").classList.toggle("ready", view === "done");
  placeDivider();
  $("#" + view + " h1").focus({ preventScroll: true });
  window.scrollTo(0, 0);
}

function editPath(value) {
  folder.value = value;
  $("#error").hidden = true;
  folder.removeAttribute("aria-invalid");
}
$("#change").onclick = () => {
  editPath($("#path").textContent);
  $("#location").showModal();
  folder.select();
};
$("#discard").onclick = () => $("#location").close();
$("#default").onclick = () => {
  editPath(defaultFolder);
  folder.focus();
};
$("#location form").onsubmit = event => {
  event.preventDefault();
  const path = folder.value.trim().replace(/\\+$/, "");
  const parts = path.split("\\");
  if (!/^[a-z]:\\/i.test(path) || parts.slice(1).some(part => !part || /[<>:"/|?*]|[. ]$/.test(part))) {
    $("#error").hidden = false;
    folder.setAttribute("aria-invalid", "true");
    folder.focus();
    return;
  }
  $("#path").textContent = path;
  $("#location").close();
  $("#change").title = "Change install location · " + path;
};

function install() {
  if (current !== "welcome" && current !== "failure") return;
  cancelling = false;
  $("#cancel").disabled = false;
  const path = $("#path").textContent;
  $("#destination").textContent = path;
  show("installing");
  progress(null);
  send("install", { path, hide: $("#hide").checked, startup: $("#startup").checked });
}
$("#install").onclick = $("#retry").onclick = install;
$("#back").onclick = () => show("welcome");
$("#launch").onclick = () => send("launch");

function requestClose() {
  if (current !== "installing") {
    send("close");
  } else if (!cancelling && !stopDialog.open) {
    stopDialog.returnValue = "continue";
    stopDialog.showModal();
  }
}
$("#close").onclick = $("#later").onclick = $("#cancel").onclick = requestClose;
stopDialog.onclose = () => {
  if (stopDialog.returnValue !== "stop" || current !== "installing") return;
  cancelling = true;
  $("#cancel").disabled = true;
  $("#stage").textContent = $("#capsule").textContent = "Cancelling…";
  send("cancel");
};
document.addEventListener("keydown", event => {
  if (event.key !== "Escape" || $("dialog[open]")) return;
  event.preventDefault();
  requestClose();
});

function progress(percent) {
  if (cancelling || current !== "installing") return;
  const waiting = percent === null;
  const label = waiting ? "" : percent + "%";
  const stage = waiting ? "Preparing setup" : percent >= 99 ? "Finishing setup" : "Installing files";
  if ($("#stage").textContent !== stage) $("#stage").textContent = stage;
  $("#percent").textContent = label;
  $("#capsule").textContent = waiting ? "Preparing…" : "Installing " + label;
  if (waiting) $("#progress").removeAttribute("value");
  else $("#progress").value = percent;
}

// All state changes beyond this window come from the native installer.
function receive(message) {
  switch (message.type) {
    case "init":
      defaultFolder = message.path;
      $("#path").textContent = defaultFolder;
      if (message.upgrade) {
        $("#change").disabled = true;
        $("#change").title = "Updates use the existing installation folder";
        $("#change b").textContent = "Current install location";
        $("#welcome p").textContent = "Quit Islet before installing this version in the same folder.";
      }
      $("#hide").checked = message.hide;
      $("#startup").checked = message.startup;
      $("#startup").disabled = message.blocked;
      if (message.blocked) $("#login").textContent = "Turned off in Windows Startup Apps.";
      $("#install").disabled = !message.bundled;
      if (!message.bundled) $("#welcome p").textContent = "Build with npm run setup to include the MSI.";
      break;
    case "progress":
      progress(message.percent);
      break;
    case "cancelled":
      show("welcome");
      break;
    case "error":
      $("#reason").textContent = message.reason;
      show("failure");
      break;
    case "done":
      $("#capsule").textContent = "✓  Islet is ready";
      $("#summary").textContent = message.note || ($("#startup").checked
        ? "Islet will start automatically the next time you sign in."
        : "Open Islet now or find it in the Start menu later.");
      $("#launch").hidden = !message.launch;
      show("done");
      break;
  }
}
send("ready");
