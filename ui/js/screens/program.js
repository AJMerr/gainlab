// Program editor: a training workout or a rest day for each weekday, and the exercises with
// their sets, rep range and rest.

import { api } from "../api.js";
import { html, icon, toast } from "../dom.js";
import { subheader } from "../parts.js";
import { openPicker } from "../picker.js";

const WEEKDAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

let draft = null;

function fromView(p) {
  const days = WEEKDAYS.map((_, weekday) => ({ weekday, training: false, name: "", exercises: [] }));
  for (const d of p?.days || []) {
    days[d.weekday] = {
      weekday: d.weekday,
      training: true,
      name: d.name,
      exercises: d.exercises.map((e) => ({
        exercise_id: e.exercise_id, name: e.name, equipment_label: e.equipment_label,
        sets: e.sets, rep_lo: e.rep_lo, rep_hi: e.rep_hi, rest_sec: e.rest_sec,
      })),
    };
  }
  return { id: p?.id || null, name: p?.name || "", days };
}

function toInput(d) {
  return {
    id: d.id,
    name: d.name,
    days: d.days.filter((day) => day.training).map((day) => ({
      weekday: day.weekday,
      name: day.name,
      exercises: day.exercises.map(({ exercise_id, sets, rep_lo, rep_hi, rest_sec }) =>
        ({ exercise_id, sets: Number(sets), rep_lo: Number(rep_lo), rep_hi: Number(rep_hi), rest_sec: Number(rest_sec) })),
    })),
  };
}

function exerciseRow(day, e, i) {
  const n = (f, label, max) => html`<label>${label}<input class="field num" inputmode="numeric" value="${e[f]}"
    data-in="num" data-w="${day.weekday}" data-i="${i}" data-f="${f}" min="0" max="${max}" aria-label="${label} for ${e.name}"></label>`;
  return html`<div class="pex">
    <div><b>${e.name}</b><div class="meta">${e.equipment_label}</div></div>
    <div class="pex-tools">
      <button class="icbtn" data-act="move" data-w="${day.weekday}" data-i="${i}" data-d="-1" aria-label="Move up" ${i === 0 ? "disabled" : ""}>${icon("up")}</button>
      <button class="icbtn" data-act="move" data-w="${day.weekday}" data-i="${i}" data-d="1" aria-label="Move down" ${i === day.exercises.length - 1 ? "disabled" : ""}>${icon("down")}</button>
      <button class="icbtn" data-act="remove" data-w="${day.weekday}" data-i="${i}" aria-label="Remove ${e.name}">${icon("trash")}</button>
    </div>
    <div class="pex-nums">${n("sets", "Sets", 10)}${n("rep_lo", "Reps from", 100)}${n("rep_hi", "Reps to", 100)}${n("rest_sec", "Rest s", 900)}</div>
  </div>`;
}

function dayCard(day) {
  return html`<section class="card pday ${day.training ? "" : "is-rest"}">
    <div class="row between"><b class="h3">${WEEKDAYS[day.weekday]}</b>
      <div class="seg" style="width:180px"><button class="${day.training ? "on" : ""}" data-act="mode" data-w="${day.weekday}" data-v="1">Training</button>
        <button class="${day.training ? "" : "on"}" data-act="mode" data-w="${day.weekday}" data-v="0">Rest</button></div></div>
    <div class="pday-body stack">
      <input class="field" placeholder="Workout name, e.g. Push" value="${day.name}" data-in="dayname" data-w="${day.weekday}" aria-label="${WEEKDAYS[day.weekday]} workout name">
      <div>${day.exercises.map((e, i) => exerciseRow(day, e, i))}</div>
      <button class="btn block" data-act="add" data-w="${day.weekday}">${icon("plus")} Add exercise</button>
    </div>
  </section>`;
}

export default {
  tab: null,

  async load() {
    draft = fromView(await api.program());
    return draft;
  },

  render(d) {
    return {
      top: subheader("#/train", d.id ? "Edit program" : "New program", d.name || "Program"),
      body: html`<div class="stack" style="margin-top:12px">
        <label class="lbl">Program name<input class="field" value="${d.name}" placeholder="e.g. Push · Pull · Legs" data-in="name"></label>
        <p class="meta">Pick training days and rest days. Planned rest days count toward your streak; a missed training day can be made up later in the week.</p>
        ${d.days.map(dayCard)}
        <div class="savebar"><button class="btn primary block xl" data-act="save">Save program</button></div>
      </div>`,
      nav: false,
    };
  },

  actions: {
    mode(ds, ctx) {
      const day = draft.days[Number(ds.w)];
      day.training = ds.v === "1";
      if (day.training && !day.name) day.name = "";
      ctx.rerender();
    },
    add(ds, ctx) {
      const day = draft.days[Number(ds.w)];
      openPicker({
        title: `Add to ${WEEKDAYS[day.weekday]}`,
        onPick(e) {
          day.exercises.push({ exercise_id: e.id, name: e.name, equipment_label: e.equipment_label, sets: 3, rep_lo: 8, rep_hi: 12, rest_sec: 90 });
          ctx.rerender();
        },
      });
    },
    move(ds, ctx) {
      const list = draft.days[Number(ds.w)].exercises;
      const i = Number(ds.i), j = i + Number(ds.d);
      if (j < 0 || j >= list.length) return;
      [list[i], list[j]] = [list[j], list[i]];
      ctx.rerender();
    },
    remove(ds, ctx) {
      draft.days[Number(ds.w)].exercises.splice(Number(ds.i), 1);
      ctx.rerender();
    },
    async save(_ds, ctx) {
      await api.saveProgram(toInput(draft));
      toast("Program saved.");
      ctx.go("#/train");
    },
  },

  inputs: {
    name(el) { draft.name = el.value; },
    dayname(el) { draft.days[Number(el.dataset.w)].name = el.value; },
    num(el) { draft.days[Number(el.dataset.w)].exercises[Number(el.dataset.i)][el.dataset.f] = el.value.replace(/\D/g, ""); },
  },
};
