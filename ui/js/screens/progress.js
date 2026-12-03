// Progress: every lift you've logged, with its estimated-max trend.

import { api } from "../api.js";
import { html, icon, fmt } from "../dom.js";
import { topbar, dateLabel } from "../parts.js";

export default {
  tab: "progress",

  load: () => api.progress(),

  render(rows) {
    const top = topbar("Progress", "Strength");
    if (!rows.length) {
      return {
        top,
        body: html`<section class="card empty">${icon("progress")}<b>Nothing to chart yet</b>
          <span>Finish a workout and each lift gets its own trend here.</span></section>`,
      };
    }
    return {
      top,
      body: html`<div class="stack">
        <p class="meta">Estimated one-rep max per session (Epley), from your best set.</p>
        <div class="card flush list">${rows.map((r) => html`
          <a class="li" href="#/exercise/${encodeURIComponent(r.exercise_id)}" style="grid-template-columns:1fr auto auto">
            <span style="min-width:0"><b>${r.name}</b><span class="meta">Last ${dateLabel(r.last_date)}</span></span>
            <gl-spark values="${JSON.stringify(r.recent)}"></gl-spark>
            <span class="num" style="color:var(--fg)">${fmt(r.best_e1rm)}<span class="unit">lb</span></span>
          </a>`)}</div>
      </div>`,
    };
  },
};
