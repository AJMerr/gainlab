// Web Components for the charts. Both draw plain SVG from a JSON attribute and use theme
// colors from CSS, so they work in light and dark.

const NS = "http://www.w3.org/2000/svg";

function parse(json, fallback) {
  try { return JSON.parse(json) ?? fallback; } catch { return fallback; }
}

function niceStep(span) {
  const raw = span / 4;
  const mag = 10 ** Math.floor(Math.log10(raw || 1));
  return [1, 2, 2.5, 5, 10].map((m) => m * mag).find((s) => s >= raw) || mag;
}

/** <gl-line-chart points='[["Nov 3", 180], ...]' label="Estimated max"></gl-line-chart> */
class LineChart extends HTMLElement {
  static observedAttributes = ["points"];
  connectedCallback() { this.draw(); }
  attributeChangedCallback() { this.draw(); }

  draw() {
    const points = parse(this.getAttribute("points"), []);
    if (points.length === 0) { this.innerHTML = ""; return; }
    const W = 340, H = 180, pl = 38, pr = 12, pt = 12, pb = 24;
    const values = points.map((p) => p[1]);
    let min = Math.min(...values), max = Math.max(...values);
    if (max - min < 1) { min -= 5; max += 5; }
    const step = niceStep(max - min);
    min = Math.floor(min / step) * step;
    max = Math.ceil(max / step) * step;
    const n = points.length;
    const x = (i) => (n === 1 ? (pl + W - pr) / 2 : pl + ((W - pl - pr) * i) / (n - 1));
    const y = (v) => pt + (H - pt - pb) * (1 - (v - min) / (max - min));

    let g = "";
    for (let v = min; v <= max + 1e-9; v += step) {
      g += `<line class="grid" x1="${pl}" x2="${W - pr}" y1="${y(v)}" y2="${y(v)}"/>`;
      g += `<text class="lbl" x="${pl - 6}" y="${y(v) + 3}" text-anchor="end">${Math.round(v)}</text>`;
    }
    const labelAt = n === 1 ? [0] : [0, n - 1];
    for (const i of labelAt) {
      const anchor = n === 1 ? "middle" : i === 0 ? "start" : "end";
      const text = String(points[i][0]).replace(/[<&]/g, "");
      g += `<text class="lbl" x="${x(i)}" y="${H - 6}" text-anchor="${anchor}">${text}</text>`;
    }
    const d = points.map((p, i) => `${i ? "L" : "M"}${x(i).toFixed(1)} ${y(p[1]).toFixed(1)}`).join("");
    const dots = n <= 24 ? points.map((p, i) => `<circle class="pt" cx="${x(i)}" cy="${y(p[1])}" r="2.5"/>`).join("") : "";
    const last = points[n - 1];
    const svg = document.createElementNS(NS, "svg");
    svg.setAttribute("class", "chart");
    svg.setAttribute("viewBox", `0 0 ${W} ${H}`);
    svg.setAttribute("role", "img");
    svg.setAttribute("aria-label", `${this.getAttribute("label") || "Chart"}: latest ${last[1]}`);
    svg.innerHTML = `${g}<path class="ar" d="${d}L${x(n - 1)} ${H - pb}L${x(0)} ${H - pb}Z"/><path class="ln" d="${d}"/>${dots}<circle class="end" cx="${x(n - 1)}" cy="${y(last[1])}" r="5"/>`;
    this.replaceChildren(svg);
  }
}

/** <gl-spark values='[180, 182, 185]'></gl-spark> */
class Spark extends HTMLElement {
  static observedAttributes = ["values"];
  connectedCallback() { this.draw(); }
  attributeChangedCallback() { this.draw(); }

  draw() {
    const values = parse(this.getAttribute("values"), []);
    if (values.length < 2) { this.innerHTML = ""; return; }
    const W = 96, H = 34;
    const min = Math.min(...values), max = Math.max(...values), span = max - min || 1;
    const pts = values.map((v, i) => [(i / (values.length - 1)) * W, 3 + (1 - (v - min) / span) * (H - 6)]);
    const d = pts.map((p, i) => `${i ? "L" : "M"}${p[0].toFixed(1)} ${p[1].toFixed(1)}`).join("");
    const e = pts[pts.length - 1];
    const svg = document.createElementNS(NS, "svg");
    svg.setAttribute("class", "chart spark");
    svg.setAttribute("viewBox", `0 0 ${W} ${H}`);
    svg.setAttribute("aria-hidden", "true");
    svg.innerHTML = `<path class="ar" d="${d}L${W} ${H}L0 ${H}Z"/><path class="ln" d="${d}" style="stroke-width:2"/><circle class="pt" cx="${e[0]}" cy="${e[1]}" r="3"/>`;
    this.replaceChildren(svg);
  }
}

customElements.define("gl-line-chart", LineChart);
customElements.define("gl-spark", Spark);
