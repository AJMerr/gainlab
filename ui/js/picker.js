// The exercise picker sheet: search the library, or add a custom exercise.

import { api } from "./api.js";
import { html, icon, openSheet, updateSheet, closeSheet, toast } from "./dom.js";

const EQUIPMENT = [
  ["barbell", "Barbell"], ["ez_bar", "EZ bar"], ["dumbbell", "Dumbbells"], ["kettlebell", "Kettlebells"],
  ["cable", "Cable"], ["machine", "Machine"], ["bands", "Bands"], ["body_only", "Bodyweight"], ["other", "Other"],
];
const MUSCLES = [
  "chest", "shoulders", "triceps", "biceps", "forearms", "lats", "middle back", "lower back", "traps",
  "abdominals", "quadriceps", "hamstrings", "glutes", "calves", "adductors", "abductors", "neck",
];

/** Opens the picker; `onPick(exercise)` gets { id, name, equipment_label, ... }. */
export function openPicker({ title = "Add exercise", onPick }) {
  let query = "";
  let results = [];
  let custom = false;
  let timer = 0;

  const view = () => html`
    <div class="row between"><h3>${title}</h3><button class="icbtn" data-act="close" aria-label="Close">${icon("close")}</button></div>
    ${custom ? html`
      <label class="lbl">Name<input class="field" id="cx-name" value="${query}" placeholder="e.g. Belt squat"></label>
      <label class="lbl">Equipment<select class="field" id="cx-eq">${EQUIPMENT.map(([k, l]) => html`<option value="${k}">${l}</option>`)}</select></label>
      <label class="lbl">Main muscle<select class="field" id="cx-muscle">${MUSCLES.map((m) => html`<option>${m}</option>`)}</select></label>
      <div class="row"><button class="btn grow" data-act="cancel-custom">Back to search</button><button class="btn primary grow" data-act="save-custom">Add exercise</button></div>`
    : html`
      <input class="field" id="pick-q" type="search" placeholder="Search exercises or muscles" value="${query}" data-in="q" autocomplete="off">
      <div class="results" id="pick-results">${list()}</div>
      <button class="linkish" data-act="custom">${icon("plus")} Can't find it? Add your own</button>`}`;

  const list = () => results.length
    ? results.map((r) => html`<button class="opt" data-act="pick" data-id="${r.id}"><b>${r.name}</b><span>${r.custom ? "Custom" : ""}</span><span>${r.equipment_label} · ${r.muscles}</span></button>`)
    : html`<p class="meta">${query ? "No matches. Try fewer words." : "Start typing, e.g. “row” or “chest”."}</p>`;

  async function search() {
    results = await api.searchExercises(query);
    const box = document.getElementById("pick-results");
    if (box) box.innerHTML = list().s;
  }

  openSheet(view(), {
    label: title,
    actions: {
      close: () => closeSheet(),
      pick(ds) {
        const found = results.find((r) => r.id === ds.id);
        closeSheet();
        if (found) onPick(found);
      },
      custom() { custom = true; updateSheet(view()); document.getElementById("cx-name")?.focus(); },
      "cancel-custom"() { custom = false; updateSheet(view()); },
      async "save-custom"() {
        const name = document.getElementById("cx-name").value;
        const eq = document.getElementById("cx-eq").value;
        const muscle = document.getElementById("cx-muscle").value;
        const added = await api.addCustomExercise(name, eq, [muscle]);
        toast(`Added ${added.name}.`);
        closeSheet();
        onPick(added);
      },
    },
    inputs: {
      q(el) {
        query = el.value;
        clearTimeout(timer);
        timer = setTimeout(() => search().catch((e) => toast(e?.message || e)), 150);
      },
    },
  });
  search().catch(() => {});
}
