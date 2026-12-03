// Train: the active program, this week's strip, every training day, and recent workouts.

import { api } from "../api.js";
import { html, icon, fmt, plural, toast } from "../dom.js";
import { topbar, missedBanners, lineup, dateLabel } from "../parts.js";

const STATUS_LABEL = {
  done: "Done", today: "Today", planned: "", rest: "Rest", missed: "Missed", made_up: "Made up", skipped: "Skipped",
};

export default {
  tab: "train",

  async load() {
    const [program, today, recent] = await Promise.all([api.program(), api.today(), api.recentSessions()]);
    return { program, today, recent };
  },

  render({ program, today, recent }) {
    const top = topbar("Train", program ? "Program" : "No program yet");
    if (!program) {
      return {
        top,
        body: html`<section class="card empty">${icon("train")}<b>No program yet</b>
          <span>Choose training days, name each workout and add exercises with sets and rep ranges.</span>
          <a class="btn primary" href="#/program">Build a program</a></section>`,
      };
    }
    const todayIdx = (new Date().getDay() + 6) % 7;
    const body = html`<div class="stack">
      <section class="card">
        <div class="row between"><span class="eyebrow">Active program</span>
          <a class="chip" href="#/settings">${icon("pin")} ${today.gym.name}</a></div>
        <h2 class="h2">${program.name}</h2>
        <p class="meta">${plural(program.days.length, "day")} a week · since ${dateLabel(program.created_on)}</p>
        <div class="row" style="margin-top:12px"><a class="btn sm" href="#/program">Edit program</a></div>
      </section>
      <div class="week">${program.week.map((w) => html`
        <div class="day ${w.status}" title="${w.date}"><span>${w.short}</span><span>${w.name || "Rest"}</span>${STATUS_LABEL[w.status] && w.status !== "rest" ? html`<span>${STATUS_LABEL[w.status]}</span>` : ""}</div>`)}</div>
      ${today.done_today ? "" : missedBanners(today.missed)}
      ${program.days.map((d) => html`
        <details class="card" ${d.weekday === todayIdx ? "open" : ""}>
          <summary><span><span class="eyebrow">${d.weekday_name}</span><br><span class="h3">${d.name}</span></span>${icon("down")}</summary>
          <div style="margin-top:12px" class="stack">
            ${lineup(d.exercises)}
            ${today.active_session ? "" : html`<button class="btn block ${d.weekday === todayIdx ? "primary" : ""}" data-act="start" data-day="${d.id}">${icon("play", "fill")} Start ${d.name}${d.weekday === todayIdx ? "" : " now"}</button>`}
          </div>
        </details>`)}
      <div class="sec-h"><span class="eyebrow">Recent workouts</span></div>
      ${recent.length ? html`<div class="card flush list">${recent.map((r) => html`
        <div class="li"><b>${r.day_name}</b><span class="num">${dateLabel(r.date)}</span>
          <span class="meta">${r.minutes} min · ${plural(r.sets, "set")}</span><span class="num">${fmt(r.volume)} lb</span></div>`)}</div>`
        : html`<p class="meta">Finished workouts show up here.</p>`}
    </div>`;
    const fab = today.active_session
      ? html`<a class="fab" href="#/workout/${today.active_session}">${icon("play", "fill")} Resume</a>`
      : today.day && !today.done_today
        ? html`<button class="fab" data-act="start" data-day="${today.day.id}">${icon("play", "fill")} Start ${today.day.name}</button>`
        : "";
    return { top, body, fab };
  },

  actions: {
    async start(ds, ctx) {
      const id = await api.startSession(ds.day, ds.makeup || null);
      ctx.go(`#/workout/${id}`);
    },
    async skip(ds, ctx) {
      await api.skipMissed(ds.date);
      toast("Marked as skipped.");
      await ctx.refresh();
    },
  },
};
