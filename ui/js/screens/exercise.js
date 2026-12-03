// One exercise: how to do it, and your history with it.

import { api } from "../api.js";
import { html, icon, lb, fmt } from "../dom.js";
import { dateLabel } from "../parts.js";

const IMAGE_BASE = "https://raw.githubusercontent.com/yuhonas/free-exercise-db/main/exercises/";

export default {
  tab: null,

  load: ([id]) => api.exerciseDetail(id),

  render(e) {
    const points = e.history.map((h) => [dateLabel(h.date), h.best_e1rm]);
    const best = Math.max(0, ...e.history.map((h) => h.best_e1rm));
    return {
      top: html`<header class="subh gx">
        <button class="icbtn" data-act="back" aria-label="Back">${icon("left")}</button>
        <div><div class="eyebrow">${e.equipment_label}</div><div class="subh-t">${e.name}</div></div><span></span></header>`,
      body: html`<div class="stack" style="margin-top:12px">
        ${e.image ? html`<img class="exhero" id="ex-img" src="${IMAGE_BASE + e.image}" alt="${e.name}" loading="lazy">` : ""}
        <p class="meta">${[e.primary.join(", "), e.secondary.length ? `also ${e.secondary.join(", ")}` : "", e.level || ""].filter(Boolean).join(" · ")}</p>
        ${e.instructions.length ? html`<details class="card"><summary>How to do it</summary><ol>${e.instructions.map((s) => html`<li>${s}</li>`)}</ol></details>` : ""}
        ${e.history.length ? html`
          <section class="card stack"><div class="row between"><span class="eyebrow">Estimated max</span><span class="num"><b style="font-size:20px">${fmt(best)}</b><span class="unit">lb best</span></span></div>
            <gl-line-chart points="${JSON.stringify(points)}" label="Estimated max"></gl-line-chart></section>
          <div class="sec-h"><span class="eyebrow">Sessions</span></div>
          <div class="card flush list">${[...e.history].reverse().map((h) => html`
            <div class="li"><b>${dateLabel(h.date)}</b><span class="num">e1RM ${lb(h.best_e1rm)}</span>
              <span class="meta">${h.sets.map((s) => `${lb(s.weight)}×${s.reps}`).join(" · ")}</span><span></span></div>`)}</div>`
        : html`<p class="meta">No sessions yet. Log this lift and its trend shows up here.</p>`}
      </div>`,
      nav: false,
    };
  },

  afterPaint() {
    // Offline or blocked: drop the picture instead of showing a broken image.
    document.getElementById("ex-img")?.addEventListener("error", (ev) => ev.target.remove(), { once: true });
  },

  actions: {
    back(_ds, ctx) {
      if (history.length > 1) history.back(); else ctx.go("#/progress");
    },
  },
};
