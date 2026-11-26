"use strict";
// isostudy notes: routing, search, theme, quizzes and interactive figures. No dependencies.
const FIGURES = JSON.parse(document.getElementById("figures").textContent);
const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const SVGNS = "http://www.w3.org/2000/svg";
const links = $$("#sidebar a");
const mounted = {};
let current = null;
const setCurrent = f => { current = f; };

// ---------- theme ----------
const root = document.documentElement;
const savedTheme = localStorage.getItem("isostudy-theme");
if (savedTheme) root.dataset.theme = savedTheme;
else if (matchMedia("(prefers-color-scheme: light)").matches) root.dataset.theme = "light";
if ($("#theme")) $("#theme").onclick = () => {
  root.dataset.theme = root.dataset.theme === "light" ? "dark" : "light";
  localStorage.setItem("isostudy-theme", root.dataset.theme);
};
if ($(".menu")) $(".menu").onclick = () => document.body.classList.toggle("nav-open");

// ---------- routing ----------
function route() {
  const id = decodeURIComponent(location.hash.slice(1)) || (links[0] && links[0].dataset.id);
  const art = document.getElementById(id);
  if (!art) return;
  $$("article.topic").forEach(a => (a.hidden = a !== art));
  links.forEach(l => l.classList.toggle("active", l.dataset.id === id));
  const i = links.findIndex(l => l.dataset.id === id);
  const [prev, next] = [links[i - 1], links[i + 1]];
  const p = $(".pager .prev", art), n = $(".pager .next", art);
  p.textContent = prev ? "← " + prev.textContent : ""; p.href = prev ? prev.getAttribute("href") : "";
  n.textContent = next ? next.textContent + " →" : ""; n.href = next ? next.getAttribute("href") : "";
  const card = $(".figure-card", art);
  if (card && !mounted[id] && FIGURES[id]) mounted[id] = FIGURES[id].style === "line" ? new LineFigure(card, FIGURES[id]) : new Figure(card, FIGURES[id]);
  Object.values(mounted).forEach(f => f !== mounted[id] && f.stop());
  current = mounted[id] || null;
  document.body.classList.remove("nav-open");
  window.scrollTo(0, 0);
}
addEventListener("hashchange", route);

// ---------- progress + search ----------
const done = links.filter(l => l.classList.contains("verified")).length;
if ($(".ready")) $(".ready").textContent = `${done} / ${links.length} topics ready`;
if ($("#search")) $("#search").addEventListener("input", e => {
  const q = e.target.value.trim().toLowerCase();
  links.forEach(l => {
    const art = document.getElementById(l.dataset.id);
    const hay = (l.textContent + " " + (q.length > 2 && art ? art.textContent : "")).toLowerCase();
    l.classList.toggle("filtered", q !== "" && !hay.includes(q));
  });
});

// ---------- quizzes ----------
$$(".quiz").forEach(quiz => {
  const qs = $$(".q", quiz), score = $(".score", quiz), retry = $(".retry", quiz);
  const update = () => {
    const answered = qs.filter(q => q.dataset.picked !== undefined);
    const right = answered.filter(q => q.dataset.picked === q.dataset.answer).length;
    score.textContent = `${right} / ${qs.length} correct`;
    retry.hidden = answered.length === 0;
  };
  qs.forEach(q => $$(".opt", q).forEach(b => (b.onclick = () => {
    if (q.dataset.picked !== undefined) return;
    q.dataset.picked = b.dataset.i;
    $$(".opt", q).forEach(o => {
      if (o.dataset.i === q.dataset.answer) o.classList.add("right");
      else if (o === b) o.classList.add("wrong");
      o.disabled = true;
    });
    $(".explain", q).hidden = false;
    update();
  })));
  retry.onclick = () => {
    qs.forEach(q => {
      delete q.dataset.picked;
      $$(".opt", q).forEach(o => { o.className = "opt"; o.disabled = false; });
      $(".explain", q).hidden = true;
    });
    update();
  };
  update();
});

// ---------- 2-D charts: a crosshair that snaps to the nearest x, one tooltip for every series ----------
$$(".chart .chit").forEach(hit => {
  const data = JSON.parse(hit.dataset.chart), svg = hit.ownerSVGElement, cx = $(".cx", svg), tip = $(".ctip", svg.parentElement);
  const colors = ["var(--c0)", "var(--c1)", "var(--c2)", "var(--c3)"];
  const fmt = v => { const a = Math.abs(v); const s = a >= 1000 ? v.toFixed(0) : a >= 10 ? v.toFixed(1) : v.toFixed(3); return (s.includes(".") ? s.replace(/0+$/, "").replace(/\.$/, "") : s).replace("-", "−"); };
  const move = e => {
    const r = svg.getBoundingClientRect(), vb = svg.viewBox.baseVal, x = (e.clientX - r.left) / r.width * vb.width;
    let best = null;
    for (const s of data.series) for (let i = 0; i < s.p.length; i++) { const d = Math.abs(s.p[i][0] - x); if (!best || d < best.d) best = { d, x: s.p[i][0], dx: s.d[i][0] }; }
    if (!best) return;
    cx.setAttribute("x1", best.x); cx.setAttribute("x2", best.x);
    tip.textContent = "";
    const head = document.createElement("div"); head.className = "th"; head.textContent = "x = " + fmt(best.dx); tip.appendChild(head);
    for (const s of data.series) {
      let k = 0, bd = Infinity;
      s.d.forEach((p, i) => { const dd = Math.abs(p[0] - best.dx); if (dd < bd) { bd = dd; k = i; } });
      const row = document.createElement("div"), key = document.createElement("i"), v = document.createElement("b"), n = document.createElement("span");
      key.style.background = colors[s.s]; v.textContent = fmt(s.d[k][1]) + " "; n.textContent = s.n;
      row.append(key, v, n); tip.appendChild(row);
    }
    tip.hidden = false;
    const px = best.x / vb.width * r.width;
    tip.style.left = Math.min(px + 12, r.width - tip.offsetWidth - 4) + "px";
    tip.style.top = (data.plot[1] / vb.height * r.height + 6) + "px";
  };
  hit.addEventListener("pointermove", move);
  hit.addEventListener("pointerleave", () => { tip.hidden = true; cx.setAttribute("x1", -10); cx.setAttribute("x2", -10); });
});

// ---------- figures ----------
class Figure {
  constructor(card, f) {
    this.f = f; this.step = 0; this.exploded = false; this.pulled = -1; this.hover = -1;
    this.timer = null; this.orderToken = 0;
    card.innerHTML = `<div class="fig-head"><span></span><div class="tools"><button class="play">▶ Play</button>${f.modular ? '<button class="explode">✣ Explode</button>' : ""}</div></div>
      <div class="stage"><svg class="fig" viewBox="0 0 ${f.w} ${f.h}" role="img"></svg><div class="tip" hidden></div></div>
      <div class="controls"><button class="prev">← Prev</button><span class="dots"></span><div class="cap"><b></b><span></span></div><button class="next">Next →</button></div>
      <div class="dossier" hidden><div><b></b><button class="redock">✕ Re-dock</button></div><p></p></div>
      ${f.modular ? '<p class="hint">Hover a part to name it · click it to pull it out · E explodes · Esc re-docks · ←/→ steps</p>' : ""}`;
    $(".fig-head span", card).textContent = f.title;
    this.card = card; this.svg = $("svg", card); this.tip = $(".tip", card);
    this.svg.setAttribute("aria-label", f.title);
    this.groups = f.parts.map((p, i) => {
      const g = document.createElementNS(SVGNS, "g");
      g.classList.add("part");
      const m = p.m >= 0 ? f.modules[p.m] : null;
      if (!m || m.fixed) g.classList.add("fixed");
      g.dataset.i = i;
      for (const [pts, cls] of p.f) {
        const poly = document.createElementNS(SVGNS, "polygon");
        poly.setAttribute("points", pts); poly.setAttribute("class", cls);
        g.appendChild(poly);
      }
      this.svg.appendChild(g);
      return g;
    });
    this.labels = document.createElementNS(SVGNS, "g");
    this.labels.classList.add("labels");
    this.svg.appendChild(this.labels);
    const dots = $(".dots", card);
    f.steps.forEach((_, i) => { const d = document.createElement("i"); d.title = `Step ${i + 1}`; d.onclick = () => this.go(i); dots.appendChild(d); });
    $(".prev", card).onclick = () => this.go(this.step - 1);
    $(".next", card).onclick = () => this.go(this.step + 1);
    $(".play", card).onclick = () => this.togglePlay();
    if (f.modular) $(".explode", card).onclick = () => this.toggleExplode();
    $(".redock", card).onclick = () => this.pull(-1);
    this.svg.addEventListener("click", e => {
      const g = e.target.closest("g.part");
      const m = g ? this.moduleOf(+g.dataset.i) : -1;
      this.pull(m >= 0 && m !== this.pulled ? m : -1);
    });
    this.svg.addEventListener("mousemove", e => {
      const g = e.target.closest("g.part");
      const m = g ? this.moduleOf(+g.dataset.i) : -1;
      if (m !== this.hover) { this.hover = m; this.render(); }
      if (m >= 0 && m !== this.pulled) {
        const r = this.card.querySelector(".stage").getBoundingClientRect();
        this.tip.hidden = false;
        this.tip.textContent = `${f.modules[m].title} · click to pull out`;
        this.tip.style.left = Math.min(e.clientX - r.left + 14, r.width - this.tip.offsetWidth) + "px";
        this.tip.style.top = (e.clientY - r.top + 14) + "px";
      } else this.tip.hidden = true;
    });
    this.svg.addEventListener("mouseleave", () => { this.hover = -1; this.tip.hidden = true; this.render(); });
    this.render(true);
  }
  moduleOf(i) { const p = this.f.parts[i]; const m = p.m >= 0 ? p.m : (p.link ? p.link[0] : -1); return m >= 0 && !this.f.modules[m].fixed ? m : -1; }
  go(i) {
    const n = this.f.steps.length;
    if (i < 0 || i >= n) return;
    this.step = i; this.render();
  }
  togglePlay() {
    if (this.timer) return this.stop();
    if (this.step === this.f.steps.length - 1) this.go(0);
    $(".play", this.card).textContent = "❚❚ Pause";
    this.timer = setInterval(() => {
      if (this.step + 1 >= this.f.steps.length) this.stop(); else this.go(this.step + 1);
    }, 2600);
  }
  stop() { clearInterval(this.timer); this.timer = null; $(".play", this.card).textContent = "▶ Play"; }
  toggleExplode() { this.exploded = !this.exploded; $(".explode", this.card).textContent = this.exploded ? "⊙ Assemble" : "✣ Explode"; this.render(); }
  pull(m) { this.pulled = m; if (m >= 0 && m === this.hover) this.tip.hidden = true; this.render(); }
  render(first) {
    const f = this.f, st = f.steps[this.step], pulled = this.pulled;
    const ex = this.exploded && !st.explode ? 1 : 0;
    const apart = ex > 0 || pulled >= 0 || st.explode || st.pull != null;
    f.parts.forEach((p, i) => {
      const g = this.groups[i];
      let [dx, dy] = st.off[i];
      const ms = p.m >= 0 ? [p.m] : p.link || [];
      let vis = st.vis[i];
      if (p.m >= 0) {
        const mod = f.modules[p.m];
        dx += mod.ex[0] * ex; dy += mod.ex[1] * ex;
        if (p.m === pulled) { dx += mod.pull[0]; dy += mod.pull[1]; }
      } else if (p.link && (ex > 0 || p.link.includes(pulled))) vis = 0; // cables unplug while apart
      g.style.transform = `translate(${dx}px,${dy}px)`;
      g.style.opacity = vis;
      const inFocus = pulled >= 0 ? ms.includes(pulled) : st.hl.includes(i);
      g.classList.toggle("hl", inFocus);
      g.classList.toggle("dim", pulled >= 0 ? !inFocus : st.hl.length > 0 && !inFocus);
      g.classList.toggle("hv", this.hover >= 0 && ms.includes(this.hover) && this.hover !== pulled);
    });
    // Paint order: switch at once when parts separate, after the move when they come back.
    const base = ex > 0 ? st.orderX : st.order;
    let order = [...f.parts.keys()].filter(i => !base.includes(i)).concat(base);
    if (pulled >= 0) order = order.filter(i => f.parts[i].m !== pulled).concat(order.filter(i => f.parts[i].m === pulled));
    const token = ++this.orderToken;
    const apply = () => { if (token === this.orderToken) { order.forEach(i => this.svg.insertBefore(this.groups[i], this.labels)); } };
    if (first || apart || !this.wasApart) apply(); else setTimeout(apply, 650);
    this.wasApart = apart;
    // Labels only describe the assembled figure.
    this.labels.textContent = "";
    for (const l of st.labels) {
      const g = document.createElementNS(SVGNS, "g"); g.classList.add("label");
      g.innerHTML = `<line x1="${l.a[0]}" y1="${l.a[1]}" x2="${l.at[0]}" y2="${l.at[1]}" stroke-width="1"/><circle cx="${l.a[0]}" cy="${l.a[1]}" r="2.6"/><rect x="${l.at[0]}" y="${l.at[1] - 11}" width="${l.w}" height="22" rx="6"/><text x="${l.at[0] + 6}" y="${l.at[1] + 4}"></text>`;
      g.querySelector("text").textContent = l.t;
      this.labels.appendChild(g);
    }
    this.labels.classList.toggle("off", ex > 0 || pulled >= 0);
    $$(".dots i", this.card).forEach((d, i) => d.classList.toggle("on", i === this.step));
    $(".cap b", this.card).textContent = `Step ${this.step + 1} of ${f.steps.length}: ${st.title}`;
    $(".cap span", this.card).textContent = st.caption;
    $(".prev", this.card).disabled = this.step === 0;
    $(".next", this.card).disabled = this.step === f.steps.length - 1;
    const dossier = $(".dossier", this.card);
    dossier.hidden = pulled < 0;
    if (pulled >= 0) {
      $("b", dossier).textContent = f.modules[pulled].title;
      $("p", dossier).textContent = f.modules[pulled].info || "A sub-assembly of this figure.";
    }
  }
}

addEventListener("keydown", e => {
  if (e.target.closest("input,textarea") || e.metaKey || e.ctrlKey || e.altKey) return;
  const f = current;
  if (e.key === "[" || e.key === "]") {
    const i = links.findIndex(l => l.classList.contains("active")) + (e.key === "]" ? 1 : -1);
    if (links[i]) location.hash = links[i].getAttribute("href");
    return;
  }
  if (!f) return;
  if (e.key === "ArrowRight") f.go(f.step + 1);
  else if (e.key === "ArrowLeft") f.go(f.step - 1);
  else if ((e.key === "e" || e.key === "E") && f.f.modular) f.toggleExplode();
  else if (e.key === "Escape") f.pull(-1);
  else if (e.key === " ") { e.preventDefault(); f.togglePlay(); }
  else return;
});
