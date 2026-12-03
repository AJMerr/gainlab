// The workout screen ("Focus"): one exercise at a time, big weight and reps dials, plate math,
// the rest timer, swaps and flags. The person always chooses the weight; it starts at what
// they used last time.

import { api } from "../api.js";
import { html, icon, lb, mmss, plural, fmt, toast, openSheet, updateSheet, closeSheet } from "../dom.js";
import { flagCard } from "../parts.js";
import { openPicker } from "../picker.js";

const EQUIPMENT_LABELS = {
  barbell: "Barbell", ez_bar: "EZ bar", dumbbell: "Dumbbells", kettlebell: "Kettlebells", cable: "Cable",
  machine: "Machine", bands: "Bands", body_only: "Bodyweight", medicine_ball: "Medicine ball",
  exercise_ball: "Exercise ball", other: "Other",
};

const state = { id: null, idx: null, edit: null, rest: null, timer: 0, platesTimer: 0 };

function currentIndex(v) {
  if (state.idx != null) return Math.min(Math.max(state.idx, 0), v.exercises.length - 1);
  const open = v.exercises.findIndex((e) => e.sets.some((s) => !s.done));
  return open >= 0 ? open : Math.max(0, v.exercises.length - 1);
}

/** The values in the dials for the next set, kept while the person adjusts them. */
function editFor(ex, j) {
  const set = ex.sets[j];
  if (!state.edit || state.edit.sx !== ex.id || state.edit.j !== j) {
    const w = set.weight ?? (ex.equipment === "body_only" ? 0 : null);
    state.edit = { sx: ex.id, j, w: w == null ? "" : lb(w), r: String(set.reps ?? ex.rep_lo) };
  }
  return state.edit;
}

function nextLabel(v, idx) {
  const ex = v.exercises[idx];
  const j = ex.sets.findIndex((s) => !s.done);
  if (j >= 0) return `${ex.name}: set ${j + 1}`;
  const next = v.exercises.find((e) => e.sets.some((s) => !s.done));
  return next ? `Next up: ${next.name}` : "That was the last set. Finish when you're ready.";
}

function restBar() {
  if (!state.rest) return "";
  const left = (state.rest.end - Date.now()) / 1000;
  return html`<div class="rest gx" id="rest"><span class="rest-fill" data-rest-bar style="width:${Math.max(0, Math.min(100, (left / state.rest.total) * 100))}%"></span>
    <span class="lbl">${icon("clock")} Rest <b data-rest-text>${mmss(left)}</b></span>
    <button data-act="rest-add">+30s</button><button data-act="rest-skip">Skip</button></div>`;
}

function startRest(seconds, label) {
  if (!seconds) { state.rest = null; return; }
  state.rest = { end: Date.now() + seconds * 1000, total: seconds, label };
  api.restStart(seconds, label).catch(() => {});
}

function tick(v) {
  const el = document.querySelector("[data-elapsed]");
  if (el && v?.started_at_ms) el.textContent = mmss((Date.now() - v.started_at_ms) / 1000);
  if (!state.rest) return;
  const left = (state.rest.end - Date.now()) / 1000;
  if (left <= 0) {
    state.rest = null;
    document.getElementById("rest")?.remove();
    try { navigator.vibrate?.([180, 80, 180]); } catch { /* not supported */ }
    toast("Rest's up.");
    return;
  }
  const text = document.querySelector("[data-rest-text]");
  if (text) text.textContent = mmss(left);
  const bar = document.querySelector("[data-rest-bar]");
  if (bar) bar.style.width = `${Math.max(0, Math.min(100, (left / state.rest.total) * 100))}%`;
}

function updatePlates(v, delay = 120) {
  clearTimeout(state.platesTimer);
  const box = document.getElementById("plates");
  if (!box) return;
  const ex = v.exercises[currentIndex(v)];
  const w = parseFloat(state.edit?.w);
  if (!ex.bar_loaded || Number.isNaN(w)) { box.innerHTML = ""; return; }
  state.platesTimer = setTimeout(async () => {
    const load = await api.plates(ex.equipment, w).catch(() => null);
    const target = document.getElementById("plates");
    if (!target) return;
    target.innerHTML = load
      ? html`<span>${lb(load.bar)} lb bar +</span>${load.per_side.length
          ? load.per_side.map((p) => html`<i class="pl p${String(p).replace(".", "_")}">${lb(p)}</i>`)
          : html`<span>nothing</span>`}<span>per side</span>`.s
      : html`<span>Can't make ${lb(w)} lb with this gym's plates</span>`.s;
  }, delay);
}

function exerciseView(v, idx) {
  const ex = v.exercises[idx];
  const n = v.exercises.length;
  const j = ex.sets.findIndex((s) => !s.done);
  const anyDone = ex.sets.some((s) => s.done);
  const next = v.exercises[idx + 1];
  const edit = j >= 0 ? editFor(ex, j) : null;

  const dials = edit ? html`
    <div class="dial"><span class="eyebrow">${ex.equipment === "body_only" ? "Added weight · lb" : "Weight · lb"}</span>
      <div class="dial-row"><button class="step" data-act="wstep" data-d="-1" aria-label="Less weight">−</button>
        <input class="dial-v" id="dial-w" inputmode="decimal" value="${edit.w}" placeholder="lb" data-in="w" aria-label="Weight">
        <button class="step" data-act="wstep" data-d="1" aria-label="More weight">+</button></div>
      <div class="plates" id="plates"></div></div>
    <div class="dial"><span class="eyebrow">Reps · target ${ex.rep_lo}–${ex.rep_hi}</span>
      <div class="dial-row"><button class="step" data-act="rstep" data-d="-1" aria-label="Fewer reps">−</button>
        <input class="dial-v" id="dial-r" inputmode="numeric" value="${edit.r}" data-in="r" aria-label="Reps">
        <button class="step" data-act="rstep" data-d="1" aria-label="More reps">+</button></div></div>
    <button class="btn primary block xl" data-act="log">${icon("check")} Log set ${j + 1} of ${ex.sets.length}</button>`
    : html`<div class="dial"><span class="eyebrow">All sets logged</span><b class="num" style="font-size:18px">${ex.sets.map((s) => `${lb(s.weight)}×${s.reps}`).join(" · ")}</b></div>
      ${next ? html`<button class="btn primary block xl" data-act="goto" data-i="${idx + 1}">Next: ${next.name} ${icon("right")}</button>`
        : html`<button class="btn primary block xl" data-act="finish">Finish workout</button>`}`;

  return html`<div class="focus">
    <div class="fx-nav">
      <button class="icbtn" data-act="goto" data-i="${idx - 1}" aria-label="Previous exercise" ${idx === 0 ? "disabled" : ""}>${icon("left")}</button>
      <div class="dots">${v.exercises.map((e, k) => html`<button class="${k === idx ? "on" : ""} ${e.sets.every((s) => s.done) ? "done" : ""}" data-act="goto" data-i="${k}" aria-label="${e.name}"></button>`)}</div>
      <button class="icbtn" data-act="goto" data-i="${idx + 1}" aria-label="Next exercise" ${idx === n - 1 ? "disabled" : ""}>${icon("right")}</button>
    </div>
    <div>
      <span class="eyebrow">Exercise ${idx + 1} of ${n} · ${ex.equipment_label}</span>
      <h2 class="fx-name">${ex.name}</h2>
      <div class="row between wrap" style="margin-top:8px">
        <span class="meta">${ex.sets.length} × ${ex.rep_lo}–${ex.rep_hi} · rest ${mmss(ex.rest_sec)}</span>
        <span class="row">${anyDone ? "" : html`<button class="chip" data-act="swap">${icon("swap")} Swap</button>`}
          <a class="chip" href="#/exercise/${encodeURIComponent(ex.exercise_id)}">History</a></span>
      </div>
      <p class="meta" style="margin-top:6px">${ex.last ? `Last time: ${ex.last.summary}` : "No history yet. Pick a starting weight you can control."}</p>
      ${ex.swap_note ? html`<p class="meta tag" style="margin-top:4px">${ex.swap_note}</p>` : ""}
    </div>
    ${flagCard(ex.flag)}${flagCard(ex.heavy)}
    <div class="setchips">${ex.sets.map((s, k) => s.done
      ? html`<button class="sc done ${s.too_heavy ? "heavy" : ""}" data-act="setmenu" data-j="${k}">${lb(s.weight)}×${s.reps}</button>`
      : html`<span class="sc ${k === j ? "cur" : ""}">Set ${k + 1}</span>`)}
      <button class="sc" data-act="addset" aria-label="Add a set">+</button></div>
    ${dials}
    ${next && edit ? html`<div class="upnext"><span>Up next</span><span><b>${next.name}</b> · ${next.sets.length} × ${next.rep_lo}–${next.rep_hi}</span></div>` : ""}
  </div>`;
}

async function openSwap(ex, ctx) {
  const options = await api.swapOptions(ex.id);
  let mode = "today";
  const apply = async (exerciseId) => {
    ctx.data = await api.swapExercise(ex.id, exerciseId, mode);
    state.edit = null;
    toast(mode === "program" ? "Swapped and saved to your program." : "Swapped for today.");
    ctx.rerender();
  };
  const view = () => html`
    <div class="row between"><h3>Swap ${ex.name}</h3><button class="icbtn" data-act="close" aria-label="Close">${icon("close")}</button></div>
    <div class="seg"><button class="${mode === "today" ? "on" : ""}" data-act="mode" data-v="today">Just today</button>
      <button class="${mode === "program" ? "on" : ""}" data-act="mode" data-v="program">Replace in program</button></div>
    <p class="meta">Same movement and muscles. What ${ctx.data.gym.name} has comes first.</p>
    <div class="results">${options.length ? options.map((o) => html`
      <button class="opt" data-act="pick" data-id="${o.id}"><b>${o.name}</b><span>${o.available ? "" : "Not at this gym"}</span>
        <span>${EQUIPMENT_LABELS[o.equipment] || o.equipment}</span></button>`) : html`<p class="meta">No close matches. Search instead.</p>`}</div>
    <button class="linkish" data-act="search">${icon("search")} Search all exercises</button>`;
  openSheet(view(), {
    label: `Swap ${ex.name}`,
    actions: {
      close: () => closeSheet(),
      mode(ds) { mode = ds.v; updateSheet(view()); },
      async pick(ds) { closeSheet(); await apply(ds.id); },
      search() {
        closeSheet();
        openPicker({ title: `Swap ${ex.name}`, onPick: (e) => apply(e.id).catch((err) => toast(err?.message || err)) });
      },
    },
  });
}

function openFinish(ctx) {
  const v = ctx.data;
  const sets = v.exercises.flatMap((e) => e.sets.filter((s) => s.done));
  const volume = sets.reduce((sum, s) => sum + s.weight * s.reps, 0);
  let confirmDiscard = false;
  const view = () => html`
    <h3>Finish ${v.day_name}?</h3>
    <p class="meta">${sets.length ? `${plural(sets.length, "set")} logged · ${fmt(volume)} lb moved.` : "Nothing logged yet, so finishing throws this workout away."}</p>
    <button class="btn primary block xl" data-act="finish">${icon("check")} Finish workout</button>
    <button class="btn block" data-act="close">Keep going</button>
    ${confirmDiscard
      ? html`<button class="btn block danger" data-act="discard">Yes, delete this workout</button>`
      : html`<button class="linkish" style="color:var(--bad)" data-act="ask-discard">Discard workout</button>`}`;
  openSheet(view(), {
    label: "Finish workout",
    actions: {
      close: () => closeSheet(),
      async finish() {
        const s = await api.finishSession(v.id);
        closeSheet();
        state.rest = null;
        toast(s.sets ? `Saved. ${plural(s.sets, "set")}, ${fmt(s.volume)} lb in ${s.minutes} min.` : "Nothing was logged, so it wasn't saved.");
        ctx.go("#/today");
      },
      "ask-discard"() { confirmDiscard = true; updateSheet(view()); },
      async discard() {
        await api.discardSession(v.id);
        closeSheet();
        state.rest = null;
        toast("Workout deleted.");
        ctx.go("#/today");
      },
    },
  });
}

export default {
  tab: null,

  async load([id]) {
    if (state.id !== id) Object.assign(state, { id, idx: null, edit: null, rest: null });
    return api.session(id);
  },

  render(v) {
    if (v.finished) {
      return {
        top: html`<header class="wkh gx"><a class="icbtn" href="#/today" aria-label="Back">${icon("left")}</a><div class="wkh-mid"><span class="eyebrow">${v.day_name}</span></div><span></span></header>`,
        body: html`<div class="empty">${icon("check")}<b>This workout is finished</b><a class="btn" href="#/today">Back to Today</a></div>`,
        nav: false,
      };
    }
    const idx = currentIndex(v);
    return {
      top: html`<header class="wkh gx">
          <a class="icbtn" href="#/today" aria-label="Back to Today">${icon("left")}</a>
          <div class="wkh-mid"><span class="eyebrow">${v.day_name} · ${v.gym.name}</span><span class="elapsed" data-elapsed>0:00</span></div>
          <button class="btn sm primary" data-act="finish">Finish</button>
        </header>${restBar()}`,
      body: v.exercises.length
        ? exerciseView(v, idx)
        : html`<div class="empty"><b>No exercises in this workout</b><span>Add some to the program, then start again.</span></div>`,
      nav: false,
    };
  },

  afterPaint(ctx) {
    tick(ctx.data);
    updatePlates(ctx.data, 0);
  },

  mount(ctx) {
    clearInterval(state.timer);
    state.timer = setInterval(() => tick(ctx.data), 250);
  },

  unmount() {
    clearInterval(state.timer);
  },

  actions: {
    goto(ds, ctx) {
      state.idx = Number(ds.i);
      ctx.rerender();
      document.getElementById("scroll").scrollTop = 0;
    },
    wstep(ds, ctx) {
      const ex = ctx.data.exercises[currentIndex(ctx.data)];
      const w = parseFloat(state.edit.w) || 0;
      state.edit.w = lb(Math.max(0, Math.round((w + Number(ds.d) * ex.step) * 10) / 10));
      ctx.rerender();
    },
    rstep(ds, ctx) {
      state.edit.r = String(Math.max(0, (parseInt(state.edit.r, 10) || 0) + Number(ds.d)));
      ctx.rerender();
    },
    async log(_ds, ctx) {
      const idx = currentIndex(ctx.data);
      const ex = ctx.data.exercises[idx];
      const w = parseFloat(state.edit.w);
      const r = parseInt(state.edit.r, 10);
      if (Number.isNaN(w)) { toast("Enter the weight you used."); return; }
      if (Number.isNaN(r)) { toast("Enter your reps."); return; }
      const v = await api.logSet(ex.id, state.edit.j, w, r);
      ctx.data = v;
      state.edit = null;
      state.idx = idx;
      startRest(ex.rest_sec, nextLabel(v, idx));
      ctx.rerender();
    },
    setmenu(ds, ctx) {
      const ex = ctx.data.exercises[currentIndex(ctx.data)];
      const j = Number(ds.j);
      const s = ex.sets[j];
      openSheet(html`<h3>Set ${j + 1}: ${lb(s.weight)} × ${s.reps}</h3>
        <p class="meta">Undo it to log it again with different numbers.</p>
        <button class="btn block danger" data-act="undo">Undo set ${j + 1}</button>
        <button class="btn block" data-act="close">Keep it</button>`, {
        actions: {
          close: () => closeSheet(),
          async undo() {
            ctx.data = await api.undoSet(ex.id, j);
            state.edit = null;
            closeSheet();
            ctx.rerender();
          },
        },
      });
    },
    async addset(_ds, ctx) {
      const ex = ctx.data.exercises[currentIndex(ctx.data)];
      ctx.data = await api.addSet(ex.id);
      ctx.rerender();
    },
    swap(_ds, ctx) {
      return openSwap(ctx.data.exercises[currentIndex(ctx.data)], ctx);
    },
    "rest-add"() {
      if (!state.rest) return;
      state.rest.end += 30000;
      state.rest.total += 30;
      const left = Math.ceil((state.rest.end - Date.now()) / 1000);
      api.restStart(left, state.rest.label).catch(() => {});
    },
    "rest-skip"(_ds, ctx) {
      state.rest = null;
      api.restCancel().catch(() => {});
      ctx.rerender();
    },
    finish(_ds, ctx) { openFinish(ctx); },
  },

  inputs: {
    w(el, ctx) {
      if (state.edit) state.edit.w = el.value;
      updatePlates(ctx.data);
    },
    r(el) {
      if (state.edit) state.edit.r = el.value;
    },
  },
};
