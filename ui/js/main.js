// App shell: hash routing, the tab bar and one delegated handler for every data-act button
// and data-in field.
//
// A screen module exports { tab, load(params), render(data, params), actions, inputs,
// mount(ctx), unmount() }. render returns { top, body, fab, nav } built with `html`.

import "./components.js";
import { html, icon, toast, closeSheet, sheetOpen, sheetHandlers } from "./dom.js";
import today from "./screens/today.js";
import train from "./screens/train.js";
import program from "./screens/program.js";
import workout from "./screens/workout.js";
import progress from "./screens/progress.js";
import exercise from "./screens/exercise.js";
import settings from "./screens/settings.js";
import gym from "./screens/gym.js";

const ROUTES = [
  [/^#?\/?(today)?$/, today],
  [/^#\/train$/, train],
  [/^#\/program$/, program],
  [/^#\/workout\/([\w-]+)$/, workout],
  [/^#\/progress$/, progress],
  [/^#\/exercise\/(.+)$/, exercise],
  [/^#\/settings$/, settings],
  [/^#\/gym\/(.*)$/, gym],
];

const TABS = [
  ["today", "Today", "#/today"],
  ["train", "Train", "#/train"],
  ["progress", "Progress", "#/progress"],
];

const view = document.getElementById("view");
let current = null;

function applyTheme() {
  let theme = null;
  try { theme = localStorage.getItem("theme"); } catch { /* storage unavailable */ }
  if (theme === "dark" || theme === "light") document.documentElement.dataset.theme = theme;
  else delete document.documentElement.dataset.theme;
}

function nav(tab) {
  return html`<nav class="nav gx">${TABS.map(([key, label, href]) => html`
    <a class="${key === tab ? "on" : ""}" href="${href}" aria-current="${key === tab ? "page" : "false"}">
      <span class="pb">${icon(key)}</span>${label}</a>`)}</nav>`;
}

function paint() {
  if (!current) return;
  const { screen, data, params } = current;
  const scroll = document.getElementById("scroll");
  const keep = scroll && current.painted ? scroll.scrollTop : 0;
  const out = screen.render(data, params);
  const showNav = out.nav !== false && Boolean(screen.tab);
  view.innerHTML = html`${out.top || ""}<main class="scroll gx ${showNav ? "" : "no-nav"}" id="scroll">${out.body}</main>${showNav ? nav(screen.tab) : ""}${out.fab || ""}`.s;
  document.getElementById("scroll").scrollTop = keep;
  current.painted = true;
  screen.afterPaint?.(ctx());
}

function ctx() {
  return {
    get data() { return current?.data; },
    set data(d) { if (current) current.data = d; },
    params: current?.params || [],
    rerender: paint,
    refresh: async () => {
      if (!current) return;
      current.data = await current.screen.load(current.params);
      paint();
    },
    go: (hash) => { location.hash = hash; },
  };
}

async function route() {
  closeSheet();
  current?.screen.unmount?.();
  const hash = location.hash || "#/today";
  const match = ROUTES.find(([re]) => re.test(hash));
  const [re, screen] = match || ROUTES[0];
  const params = (hash.match(re) || []).slice(1).map((p) => (p ? decodeURIComponent(p) : p));
  const token = Symbol("route");
  current = { screen, params, data: null, token, painted: false };
  try {
    const data = await screen.load(params);
    if (current?.token !== token) return;
    current.data = data;
    paint();
    screen.mount?.(ctx());
  } catch (err) {
    view.innerHTML = html`<main class="scroll gx"><div class="empty">${icon("flag")}<b>Something went wrong</b><span>${String(err?.message || err)}</span><a class="btn" href="#/today">Back to Today</a></div></main>`.s;
  }
}

// Actions get (dataset, ctx, el, event); input handlers get (el, ctx, event).
async function run(handler, ...args) {
  try {
    await handler(...args);
  } catch (err) {
    toast(err?.message || err);
  }
}

document.addEventListener("click", (event) => {
  const inSheet = event.target.closest("#sheet-host");
  if (inSheet && event.target.matches("[data-scrim]")) { closeSheet(); return; }
  const el = event.target.closest("[data-act]");
  if (!el || el.disabled) return;
  const actions = inSheet ? sheetHandlers().actions : current?.screen.actions || {};
  const handler = actions[el.dataset.act];
  if (handler) { event.preventDefault(); run(handler, el.dataset, ctx(), el, event); }
});

for (const type of ["input", "change"]) {
  document.addEventListener(type, (event) => {
    const el = event.target.closest("[data-in]");
    if (!el) return;
    const inputs = el.closest("#sheet-host") ? sheetHandlers().inputs : current?.screen.inputs || {};
    const handler = inputs[el.dataset.in];
    if (handler && (type === "input" || el.type === "checkbox" || el.tagName === "SELECT")) run(handler, el, ctx(), event);
  });
}

document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && sheetOpen()) closeSheet();
});

window.addEventListener("hashchange", route);
document.addEventListener("visibilitychange", () => {
  // Coming back to the app on a new day should show the new day.
  if (document.visibilityState === "visible" && current && current.screen.tab) ctx().refresh().catch(() => {});
});

applyTheme();
route();
