// Today: the workout for the day on top, then a readout of the week and anything that needs
// attention.

import { api } from "../api.js";
import { html, icon, fmt, plural, toast } from "../dom.js";
import { topbar, missedBanners, lineup, signal, dateLabel } from "../parts.js";

function workoutCard(t) {
  if (t.active_session) {
    return html`<section class="card wcard"><span class="eyebrow">In progress</span>
      <h2 class="h2">Workout underway</h2><p class="meta">Pick up where you left off.</p>
      <a class="btn primary block" href="#/workout/${t.active_session}">${icon("play", "fill")} Resume workout</a></section>`;
  }
  if (t.done_today) {
    const d = t.done_today;
    return html`<section class="card wcard"><span class="eyebrow">Today · ${d.day_name}</span>
      <h2 class="h2">Workout done</h2>
      <p class="meta">${d.minutes} min · ${plural(d.sets, "set")} · ${fmt(d.volume)} lb moved</p></section>`;
  }
  if (t.day) {
    const flags = t.flags.length;
    return html`<section class="card wcard">
      <div class="row between"><span class="eyebrow">Today · ${t.weekday_name}</span>
        ${flags ? html`<span class="chip warn">${icon("flag")} ${plural(flags, "flag")}</span>` : ""}</div>
      <h2 class="h2">${t.day.name}</h2>
      <p class="meta">${plural(t.day.exercises.length, "exercise")} · ${t.gym.name}</p>
      <button class="btn primary block" data-act="start" data-day="${t.day.id}">${icon("play", "fill")} Start workout</button></section>`;
  }
  return html`<section class="card wcard"><span class="eyebrow">Today · ${t.weekday_name}</span>
    <h2 class="h2">Rest day</h2>
    <p class="meta">${t.next_day ? `Next up: ${t.next_day.name} on ${t.next_day.weekday_name}.` : "Recovery counts toward your streak."}</p></section>`;
}

function readout(t) {
  const missed = t.missed[0];
  const streakNote = missed
    ? html`<small class="warn">make up ${missed.day_name} to restore it</small>`
    : html`<small>days on plan · rest days count</small>`;
  return html`<div class="readout">
    <a class="cell" href="#/train"><span class="eyebrow">Streak</span><b class="acc">${t.streak}<span class="unit">d</span></b>${streakNote}</a>
    <a class="cell" href="#/train"><span class="eyebrow">This week</span><b>${t.week_done}<span class="unit">/ ${t.week_planned}</span></b><small>workouts</small></a>
    <a class="cell" href="#/progress"><span class="eyebrow">Volume</span><b>${t.week_volume >= 10000 ? `${(t.week_volume / 1000).toFixed(1)}k` : fmt(t.week_volume)}</b><small>lb this week</small></a>
    <a class="cell" href="#/train"><span class="eyebrow">Flags</span><b>${t.flags.length}</b><small>on today's lifts</small></a>
  </div>`;
}

export default {
  tab: "today",

  load: () => api.today(),

  render(t) {
    const top = topbar("Today", `${t.weekday_name.slice(0, 3)} · ${dateLabel(t.date)}`);
    if (!t.program) {
      return {
        top,
        body: html`<div class="stack"><section class="card empty">${icon("calendar")}
          <b>Set up your week</b><span>Pick your training days and the exercises for each. Rest days count toward your streak.</span>
          <a class="btn primary" href="#/program">Build a program</a></section></div>`,
      };
    }
    const signals = t.flags.map((f) =>
      signal(`${f.exercise_name}: ${f.flag.title.toLowerCase()}`, f.flag.detail, f.flag.kind, "#/train"));
    const body = html`<div class="stack">
      ${missedBanners(t.done_today ? [] : t.missed)}
      ${workoutCard(t)}
      ${readout(t)}
      ${signals.length ? html`<div class="sec-h"><span class="eyebrow">Needs attention</span></div>${signals}` : ""}
      ${t.day && !t.done_today ? html`<div class="sec-h"><span class="eyebrow">Today's lineup</span><span class="meta">${t.program.name}</span></div>${lineup(t.day.exercises)}` : ""}
    </div>`;
    const fab = t.active_session
      ? html`<a class="fab" href="#/workout/${t.active_session}">${icon("play", "fill")} Resume</a>`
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
