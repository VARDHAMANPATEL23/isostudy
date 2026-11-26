// ---------- line-style figures ----------
// Rounded solids drawn as one silhouette and one crease, answering the pointer. Two clocks:
// a choice (which module) runs on a 700 ms tween on (.32, .72, 0, 1); a continuous input
// (where the pointer is, in a field) runs on a spring, k 100 · c 18 · m 1. The pointer is
// tested against the rest pose, never the moving one, so nothing flickers. Motion spreads out
// from the touched module, staggered by distance, and every reach is clamped. Names live in
// the read-out and the notes under the stage; the drawing holds no words. The frame loop runs
// only while something moves, sleeps offscreen, and lands at once under reduced motion.
const LF = (() => {
  const reduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
  const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
  const lerp = (a, b, t) => a + (b - a) * t;
  function bezier(x1, y1, x2, y2) {
    const cx = 3 * x1, bx = 3 * (x2 - x1) - cx, ax = 1 - cx - bx, cy = 3 * y1, by = 3 * (y2 - y1) - cy, ay = 1 - cy - by;
    const X = u => ((ax * u + bx) * u + cx) * u, Y = u => ((ay * u + by) * u + cy) * u, dX = u => (3 * ax * u + 2 * bx) * u + cx;
    return t => {
      if (t <= 0) return 0; if (t >= 1) return 1;
      let u = t;
      for (let i = 0; i < 8; i++) { const e = X(u) - t; if (Math.abs(e) < 1e-5) break; const d = dX(u); if (Math.abs(d) < 1e-6) break; u -= e / d; }
      if (!(u >= 0 && u <= 1) || Math.abs(X(u) - t) > 1e-4) { let lo = 0, hi = 1; u = t; for (let i = 0; i < 24; i++) { if (X(u) < t) lo = u; else hi = u; u = (lo + hi) / 2; } }
      return Y(u);
    };
  }
  const EASE = bezier(0.32, 0.72, 0, 1);
  const tween = (v, dur = 700) => ({ from: v, to: v, t0: -1e9, dur });
  const tval = (tw, now) => tw.from + (tw.to - tw.from) * (reduced() ? 1 : EASE(clamp((now - tw.t0) / tw.dur, 0, 1)));
  const tset = (tw, to, now, delay = 0) => { if (tw.to === to) return; tw.from = tval(tw, now); tw.to = to; tw.t0 = now + delay; };
  const tdone = (tw, now) => reduced() || now >= tw.t0 + tw.dur;
  const spring = x => ({ x, v: 0, t: x });
  function stepS(sp, dt) {
    if (reduced()) { sp.x = sp.t; sp.v = 0; return false; }
    const n = Math.max(1, Math.ceil(dt * 240)), h = dt / n;
    for (let i = 0; i < n; i++) { const a = -100 * (sp.x - sp.t) - 18 * sp.v; sp.v += a * h; sp.x += sp.v * h; }
    if (Math.abs(sp.x - sp.t) < 0.01 && Math.abs(sp.v) < 0.1) { sp.x = sp.t; sp.v = 0; return false; }
    return true;
  }
  const d = (pts, close) => {
    if (pts.length < 4) return "";
    let s = "M" + pts[0].toFixed(1) + " " + pts[1].toFixed(1);
    for (let i = 2; i < pts.length; i += 2) s += "L" + pts[i].toFixed(1) + " " + pts[i + 1].toFixed(1);
    return close ? s + "Z" : s;
  };
  function inside(x, y, p, ox, oy) {
    let odd = false;
    for (let i = 0, j = p.length - 2; i < p.length; j = i, i += 2) {
      const ax = p[i] + ox, ay = p[i + 1] + oy, bx = p[j] + ox, by = p[j + 1] + oy;
      if ((ay > y) !== (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax) odd = !odd;
    }
    return odd;
  }
  function hull(pts) {
    const p = pts.slice().sort((a, b) => a[0] - b[0] || a[1] - b[1]);
    const x = (o, a, b) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    const lo = [], up = [];
    for (const q of p) { while (lo.length > 1 && x(lo[lo.length - 2], lo[lo.length - 1], q) <= 0) lo.pop(); lo.push(q); }
    for (let i = p.length - 1; i >= 0; i--) { const q = p[i]; while (up.length > 1 && x(up[up.length - 2], up[up.length - 1], q) <= 0) up.pop(); up.push(q); }
    lo.pop(); up.pop();
    return lo.concat(up).flat();
  }
  // A tapered track between screen points a and b, half width w at a: discs flattened like
  // the ground they lie on.
  function track(a, b, w) {
    const pts = [], w1 = w * 0.44;
    for (let k = 0; k < 20; k++) {
      const t = k / 20 * Math.PI * 2, c = Math.cos(t), s = Math.sin(t) * 0.5;
      pts.push([a[0] + w * c, a[1] + w * s], [b[0] + w1 * c, b[1] + w1 * s]);
    }
    return hull(pts);
  }
  function tube(p, w) {
    const n = p.length / 2, P = i => [p[2 * i], p[2 * i + 1]];
    const nrm = (a, b) => { const dx = b[0] - a[0], dy = b[1] - a[1], l = Math.hypot(dx, dy) || 1; return [-dy / l, dx / l]; };
    const L = [], R = [];
    for (let i = 0; i < n; i++) {
      const na = i > 0 ? nrm(P(i - 1), P(i)) : nrm(P(0), P(1)), nb = i + 1 < n ? nrm(P(i), P(i + 1)) : na;
      let m = [na[0] + nb[0], na[1] + nb[1]]; const ml = Math.hypot(m[0], m[1]) || 1; m = [m[0] / ml, m[1] / ml];
      const k = Math.min(w / Math.max(m[0] * na[0] + m[1] * na[1], 0.35), w * 2.5), q = P(i);
      L.push(q[0] + m[0] * k, q[1] + m[1] * k); R.push(q[0] - m[0] * k, q[1] - m[1] * k);
    }
    const out = L.slice(), cap = (c, f) => { const a0 = Math.atan2(f[1] - c[1], f[0] - c[0]); for (let s = 1; s < 8; s++) { const a = a0 - Math.PI * s / 8; out.push(c[0] + w * Math.cos(a), c[1] + w * Math.sin(a)); } };
    cap(P(n - 1), [L[L.length - 2], L[L.length - 1]]);
    for (let i = n - 1; i >= 0; i--) out.push(R[2 * i], R[2 * i + 1]);
    cap(P(0), [R[0], R[1]]);
    return out;
  }
  // Field falloff: 1 under the pointer, .31 at 42 % of the reach, .09 at the edge, 0 beyond.
  const fall = x => x < 0.42 ? lerp(1, 0.31, x / 0.42) : x < 1 ? lerp(0.31, 0.09, (x - 0.42) / 0.58) : 0;
  return { tween, tval, tset, tdone, spring, stepS, d, inside, track, tube, fall, clamp, reduced };
})();


function getAcademicDossier(mod, figureTitle) {
  const text = (mod.id + " " + mod.title + " " + (mod.info || "") + " " + figureTitle).toLowerCase();

  if (text.includes("db") || text.includes("data") || text.includes("platter") || text.includes("storage") || text.includes("persist")) {
    return {
      academic: "Database & Persistence Tier: Subject to state integrity testing, ACID transaction guarantees (Atomicity, Consistency, Isolation, Durability), deadlock avoidance, connection pooling saturation limits, and transactional database rollback isolation during concurrent multi-threaded test runs.",
      industrial: "Industrial Architecture: Distributed relational database (e.g. PostgreSQL, MySQL) or persistent document store with read replicas, write-ahead logging (WAL), connection pooling (PgBouncer), and containerized volume mounts.",
      verification: "Verification Strategy & Test Oracle: Test suites employ transactional rollbacks per scenario (@Transactional), deterministic database fixture seeding, schema migration validation (Liquibase/Flyway), and boundary validation on primary/foreign key constraints."
    };
  }

  if (text.includes("blade") || text.includes("sut") || text.includes("compute") || text.includes("server") || text.includes("app") || text.includes("system") || text.includes("core")) {
    return {
      academic: "System Under Test (SUT) / Core Compute Engine: Executes core business logic, domain services, and computational algorithms. Evaluated against functional specification requirements, boundary conditions, unhandled exceptions, and memory allocation profiling.",
      industrial: "Industrial Architecture: Microservices running in Docker containers orchestrated via Kubernetes, serving REST, GraphQL, or gRPC endpoints with circuit breakers, thread pools, and horizontal autoscaling.",
      verification: "Verification Strategy & Test Oracle: Comprehensive unit test suites (JUnit/Pytest/Jest) exercising internal branch coverage (McCabe Cyclomatic Complexity), API contract tests (Pact), and automated regression smoke tests in CI."
    };
  }

  if (text.includes("term") || text.includes("client") || text.includes("screen") || text.includes("ui") || text.includes("keyboard") || text.includes("laptop") || text.includes("user")) {
    return {
      academic: "Client Interface & User Boundary: The presentation layer mediating human-computer interaction. Validated for user accessibility (WCAG 2.1 AA compliance), input sanitization, dynamic DOM rendering, cross-browser CSS fidelity, and stateful session retention.",
      industrial: "Industrial Architecture: Modern Single Page Application (SPA / React / Next.js / Vue) rendering responsive interfaces, progressive web app service workers, and accessibility tree nodes (aria-*).",
      verification: "Verification Strategy & Test Oracle: Automated end-to-end test suites (Playwright, Selenium) encapsulated within strict Page Object Models (POM), querying resilient locators (data-testid), and applying event-driven explicit polling waits to eliminate flakiness."
    };
  }

  if (text.includes("gw") || text.includes("gateway") || text.includes("external") || text.includes("api") || text.includes("router")) {
    return {
      academic: "External Gateway & Third-Party Integrations: The architectural perimeter interfacing with external boundaries, foreign APIs, payment rails, and cloud services. Tested for network latency tolerance, error code propagation, and protocol compatibility.",
      industrial: "Industrial Architecture: API Gateway (Kong, Envoy, AWS API Gateway) handling TLS termination, rate limiting, token authentication (OAuth2/JWT), and asynchronous message brokering.",
      verification: "Verification Strategy & Test Oracle: Test doubles (Mocks, Stubs, Virtual Services via WireMock or Mockoon) injecting simulated transient network failures (HTTP 503, 504), chaos fault injection, and token validation assertions."
    };
  }

  if (text.includes("bus") || text.includes("conduit") || text.includes("pipe") || text.includes("rail") || text.includes("flow") || text.includes("link") || text.includes("wire")) {
    return {
      academic: "High-Speed Communication Bus & Interconnect Pipeline: Carries structured payloads, remote procedure calls (RPC), and control signals between tiers. Validated against concurrency race conditions, payload serialization integrity, and backpressure bottlenecks.",
      industrial: "Industrial Architecture: Low-latency transport layer (gRPC over HTTP/2, WebSocket duplex streaming, or Kafka/RabbitMQ event queues) with binary protobuf / JSON payloads.",
      verification: "Verification Strategy & Test Oracle: Concurrency stress tests verifying thread-safe message queues, end-to-end traceability headers (OpenTelemetry correlation IDs), and throughput benchmarking under peak transactional loads."
    };
  }

  if (text.includes("gauge") || text.includes("dial") || text.includes("caliper") || text.includes("scale") || text.includes("metric") || text.includes("perf") || text.includes("rt")) {
    return {
      academic: "Precision Quality Bench & Measurement Oracle: Quantifies software quality metrics, non-functional performance benchmarks, code coverage percentages, and execution response times against formal Service Level Agreements (SLAs).",
      industrial: "Industrial Architecture: APM & Telemetry engine (Prometheus, Grafana, Datadog) tracking CPU/memory saturation, Garbage Collection pause times, and p95/p99 request latencies.",
      verification: "Verification Strategy & Test Oracle: Automated performance gating thresholds configured in CI/CD pipelines (e.g. k6, JMeter, Gatling) that fail the build if median latency exceeds 200ms or error rate exceeds 0.01%."
    };
  }

  if (text.includes("balance") || text.includes("lamp") || text.includes("verdict") || text.includes("oracle") || text.includes("cmp") || text.includes("pass") || text.includes("fail")) {
    return {
      academic: "Test Oracle & Comparator Mechanism: The formal decision engine that compares actual execution state against expected outcomes to produce an unambiguous verdict (Pass / Fail / Inconclusive).",
      industrial: "Industrial Architecture: Continuous Testing test runner assertion engine (e.g., AssertJ, Playwright expect, Hamcrest matchers) integrated with automated defect issue tracking (Jira).",
      verification: "Verification Strategy & Test Oracle: Strict equivalence checks, deep object diffing, schema validation against JSON-Schema/OpenAPI specs, and automated snapshot regression comparisons."
    };
  }

  if (text.includes("crate") || text.includes("token") || text.includes("defect") || text.includes("bug") || text.includes("rework") || text.includes("puck")) {
    return {
      academic: "Defect Tracking & Fault Lifecycle: Models defect discovery, triage, resolution, and verification. Demonstrates the Defect Lifecycle (New -> Assigned -> Fixed -> Retest -> Closed / Reopened) and Pareto clustering.",
      industrial: "Industrial Architecture: Defect management and issue tracking system (Jira, Bugzilla, Linear) linked directly to Git commit hashes and automated CI regression pipelines.",
      verification: "Verification Strategy & Test Oracle: Regression test verification ensuring that defect resolution commits include regression tests that reproduce the defect (Red) and verify the fix (Green) without re-introducing legacy defects."
    };
  }

  if (text.includes("plan") || text.includes("rules") || text.includes("spec") || text.includes("sheet") || text.includes("clipboard") || text.includes("req")) {
    return {
      academic: "Test Planning & Requirements Baseline: Defines testing scope, entry/exit criteria, resource allocation, and risk-based test strategy. Formally maps business requirements to bidirectional traceability matrices (RTM).",
      industrial: "Industrial Architecture: Agile Test Management suite (TestRail, Zephyr, Xray) synchronizing user stories and acceptance criteria (Given-When-Then BDD Gherkin specs).",
      verification: "Verification Strategy & Test Oracle: Static testing reviews (walkthroughs, formal inspections, peer code reviews) detecting ambiguities, contradictory rules, and missing boundary cases prior to code authoring."
    };
  }

  return {
    academic: "Academic STQA Curriculum Role: " + mod.title + " represents a core architectural module within the testing apparatus. Evaluates structural boundaries, component dependencies, and operational tolerances according to IEEE/ISTQB verification standards.",
    industrial: "Industrial Implementation: Enterprise implementation as a modular subsystem with dedicated configuration, resilient error handlers, and telemetry logging in the production stack.",
    verification: "Verification Strategy & Test Oracle: " + (mod.info || "Evaluated through automated test assertions, interface contracts, and regression coverage benches.")
  };
}

class LineFigure {
  constructor(card, f) {
    this.f = f; this.step = 0; this.ch = -1; this.pulled = -1; this.user = 0; this.visible = false;
    this.playing = null; this.raf = 0; this.last = 0; this.phase = 0;
    const A = f.answer || { kind: "lift", rest: 0.12, mark: -1, tour: [], reach: [0, -20] };
    this.A = A;
    card.classList.add("lf");
    card.innerHTML = `<div class="fig-head"><span class="fig-title"></span><div class="tools"><button class="play">▶ Tour</button>${f.modular ? '<button class="explode">✣ Explode</button>' : ""}</div></div>
      <div class="step-tabs"></div>
      <div class="stage"><svg class="fig" viewBox="0 0 ${f.w} ${f.h}" role="img"></svg><div class="readout"></div></div>
      <div class="chips-bar"><span class="chips-label">INSPECT MODULE:</span><div class="chips-list"></div></div>
      <div class="notes"></div>
      <div class="controls"><button class="prev">← Prev</button><span class="dots"></span><div class="cap"><b></b><span></span></div><button class="next">Next →</button></div>
      <div class="dossier" hidden>
        <div class="dossier-header">
          <div><span class="dossier-badge">COMPONENT INSPECTION DOSSIER</span><h3 class="dossier-title"></h3></div>
          <button class="redock">✕ Re-dock Component</button>
        </div>
        <div class="dossier-body">
          <div class="dossier-section"><h4>Academic STQA Curriculum Theory</h4><p class="dossier-academic"></p></div>
          <div class="dossier-section"><h4>Industrial Engineering Specification</h4><p class="dossier-industrial"></p></div>
          <div class="dossier-section"><h4>Verification Strategy & Test Oracle</h4><p class="dossier-verification"></p></div>
        </div>
      </div>
      <p class="hint">Touch a part to lift it · click to eject and inspect · E explodes · Esc re-docks · ←/→ steps</p>`;
    $(".fig-head span", card).textContent = f.title;
    this.card = card; this.svg = $("svg", card); this.read = $(".readout", card); this.notesEl = $(".notes", card);
    this.svg.setAttribute("aria-label", f.title);
    const now = performance.now(), st = f.steps[0];
    const mk = (tag, cls, parent) => { const e = document.createElementNS(SVGNS, tag); if (cls) e.setAttribute("class", cls); parent.appendChild(e); return e; };
    this.P = f.parts.map((p, i) => {
      if (!p) return null;
      const g = mk("g", "lp col-" + (p.col !== undefined ? p.col : 0), this.svg);
      g.dataset.id = p.id || "";
      g.dataset.m = p.m !== undefined ? p.m : -1;
      let sil, cr = null, dots = [];
      if (p.k === "m") {
        // lines on a surface: slats, rules, vents, grids, dashed guides
        sil = mk("path", ["mk lo", "mk mid", "mk dash"][p.st] || "mk lo", g);
        sil.setAttribute("d", p.g.map(sg => LF.d(sg, false)).join(""));
      } else if (p.k === "d") {
        // flat dots: codes, lamps, ports
        sil = mk("g", "dots", g);
        p.g.forEach((ring, k) => { const e = mk("path", ["dot off", "dot m", "dot"][p.t[k]] || "dot m", sil); e.setAttribute("d", LF.d(ring, true)); });
      } else {
        sil = mk("path", "sil", g); sil.setAttribute("d", LF.d(p.s, true) + (p.e ? LF.d(p.e, false) : ""));
        cr = p.c && p.c.length >= 4 ? mk("path", "cr", g) : null;
        if (cr) cr.setAttribute("d", LF.d(p.c, false));
        dots = p.k === "t" && p.link ? [0, 1, 2].map(() => { const e = mk("ellipse", "dot m", g); e.setAttribute("rx", "2.4"); e.setAttribute("ry", "1.3"); return e; }) : [];
      }
      return { p, g, sil, cr, dots, ox: LF.tween(st.off[i][0]), oy: LF.tween(st.off[i][1]), vis: LF.tween(st.vis[i]), lift: LF.spring(0), at: "" };
    });
    this.M = f.modules.map((m, j) => ({ m, mx: LF.tween(st.mo[j][0]), my: LF.tween(st.mo[j][1]), lift: LF.tween(0), sx: LF.tween(0), sy: LF.tween(0), pull: LF.tween(0) }));
    this.ex = LF.tween(st.explode ? 0 : A.rest);
    const dots = $(".dots", card);
    f.steps.forEach((_, i) => { const e = document.createElement("i"); e.title = `Step ${i + 1}`; e.onclick = () => this.go(i); dots.appendChild(e); });
    const tabsEl = $(".step-tabs", card);
    if (tabsEl) {
      f.steps.forEach((st, i) => {
        const tab = document.createElement("button");
        tab.className = "step-tab" + (i === 0 ? " active" : "");
        tab.textContent = `${i + 1}. ${st.title}`;
        tab.onclick = () => this.go(i);
        tabsEl.appendChild(tab);
      });
    }
    const chipsList = $(".chips-list", card);
    if (chipsList) {
      f.modules.forEach((m, j) => {
        if (m.fixed && !m.title) return;
        const chip = document.createElement("button");
        chip.className = "comp-chip";
        chip.textContent = "⚙️ " + m.title;
        chip.dataset.m = j;
        chip.title = m.info || m.title;
        chip.onpointerenter = () => { this.stopPlay(); this.choose(j, performance.now()); this.wake(); };
        chip.onpointerleave = () => { if (!this.playing && this.pulled < 0) { this.choose(-1, performance.now()); this.wake(); } };
        chip.onclick = () => this.pull(this.pulled === j ? -1 : j);
        chipsList.appendChild(chip);
      });
    }
    $(".prev", card).onclick = () => this.go(this.step - 1);
    $(".next", card).onclick = () => this.go(this.step + 1);
    $(".play", card).onclick = () => this.togglePlay();
    if (f.modular) $(".explode", card).onclick = () => this.toggleExplode();
    $(".redock", card).onclick = () => this.pull(-1);
    const pt = e => { const r = this.svg.getBoundingClientRect(); return [(e.clientX - r.left) / r.width * f.w, (e.clientY - r.top) / r.height * f.h]; };
    this.svg.addEventListener("pointermove", e => { this.stopPlay(); this.point(pt(e)); });
    this.svg.addEventListener("pointerleave", () => { if (!this.playing) this.point(null); });
    this.svg.addEventListener("click", e => { this.stopPlay(); this.point(pt(e)); this.pull(this.ch >= 0 && this.ch !== this.pulled ? this.ch : -1); });
    card.addEventListener("pointerenter", () => typeof setCurrent === "function" && setCurrent(this));
    new IntersectionObserver(es => { for (const e of es) { this.visible = e.isIntersecting; if (this.visible) this.wake(); } }, { rootMargin: "80px" }).observe(this.svg);
    this.order = null;
    this.go(0, true);
  }
  wake() { if (!this.raf) { this.last = performance.now(); this.raf = requestAnimationFrame(t => this.tick(t)); } }
  // Module offset now (current values) or at rest (targets: what the pointer is tested against).
  mod(j, now, rest) {
    const M = this.M[j], m = M.m, f = this.f;
    const v = tw => rest ? tw.to : LF.tval(tw, now);
    const e = m.fixed ? 0 : v(this.ex), pl = m.fixed ? 0 : v(M.pull);
    let x = v(M.mx) + m.ex[0] * e + m.pull[0] * pl, y = v(M.my) + m.ex[1] * e + m.pull[1] * pl;
    if (!rest && !m.fixed) { const l = v(M.lift); x += this.A.reach[0] * l + v(M.sx); y += this.A.reach[1] * l + v(M.sy); }
    return [x, y];
  }
  // The module under a point, tested on the rest pose, front to back.
  pick(q) {
    if (!q) return -1;
    const order = (this.order || []).slice().reverse();
    for (const i of order) {
      const P = this.P[i]; if (!P || !P.vis.to || !P.p.s || P.p.s.length < 6) continue;
      const j = P.p.m; if (j < 0 || this.M[j].m.fixed) continue;
      const [mx, my] = this.mod(j, 0, true);
      if (LF.inside(q[0], q[1], P.p.s, P.ox.to + mx, P.oy.to + my)) return j;
    }
    let best = -1, bd = this.f.w * 0.07;
    this.M.forEach((M, j) => {
      if (M.m.fixed) return;
      const [mx, my] = this.mod(j, 0, true), dd = Math.hypot(q[0] - M.m.c[0] - mx, q[1] - M.m.c[1] - my);
      if (dd < bd) { bd = dd; best = j; }
    });
    return best;
  }
  point(q) {
    const now = performance.now();
    if (this.A.kind === "field") {
      const R = this.f.w * 0.32;
      this.P.forEach((P, i) => {
        if (!P || P.p.m < 0) return;
        const c = this.f.modules[P.p.m].c, [mx, my] = this.mod(P.p.m, 0, true);
        const cx = (P.cx ??= this.centre(P.p.s)), x = cx[0] + P.ox.to + mx, y = cx[1] + P.oy.to + my;
        P.lift.t = q ? LF.fall(Math.hypot(q[0] - x, q[1] - y) / R) : 0;
      });
    }
    this.choose(this.pick(q), now);
    this.wake();
  }
  centre(s) { let a = 1e9, b = 1e9, c = -1e9, e = -1e9; for (let i = 0; i < s.length; i += 2) { a = Math.min(a, s[i]); c = Math.max(c, s[i]); b = Math.min(b, s[i + 1]); e = Math.max(e, s[i + 1]); } return [(a + c) / 2, (b + e) / 2]; }
  choose(j, now) {
    if (j === this.ch) return;
    const from = this.ch;
    this.ch = j;
    const lift = this.A.kind === "lift";
    const at = j >= 0 ? j : from;
    const c0 = at >= 0 ? this.f.modules[at].c : [0, 0];
    const dist = this.M.map(M => Math.hypot(M.m.c[0] - c0[0], M.m.c[1] - c0[1]));
    const rank = dist.map((dd, k) => dist.filter(x => x < dd).length);
    this.M.forEach((M, k) => {
      const delay = rank[k] * 45;
      LF.tset(M.lift, lift && k === j ? 1 : 0, now, k === j ? 0 : delay);
      let sx = 0, sy = 0;
      if (lift && j >= 0 && k !== j && !M.m.fixed && dist[k] > 1) {
        const s = 9 * LF.clamp(1 - dist[k] / (this.f.w * 0.75), 0.18, 1);
        sx = (M.m.c[0] - c0[0]) / dist[k] * s; sy = (M.m.c[1] - c0[1]) / dist[k] * s * 0.6;
      }
      LF.tset(M.sx, sx, now, delay); LF.tset(M.sy, sy, now, delay);
    });
    this.paintState();
  }
  go(i, first) {
    const n = this.f.steps.length;
    if (i < 0 || i >= n) return;
    this.step = i;
    const now = performance.now(), st = this.f.steps[i];
    this.P.forEach((P, k) => { if (!P) return; LF.tset(P.ox, st.off[k][0], now); LF.tset(P.oy, st.off[k][1], now); LF.tset(P.vis, st.vis[k], now); });
    this.M.forEach((M, j) => { LF.tset(M.mx, st.mo[j][0], now); LF.tset(M.my, st.mo[j][1], now); });
    LF.tset(this.ex, st.explode ? 0 : this.user ? 1 : this.A.rest, now);
    if (first) { this.P.forEach(P => P && [P.ox, P.oy, P.vis].forEach(t => (t.from = t.to))); this.M.forEach(M => [M.mx, M.my].forEach(t => (t.from = t.to))); this.ex.from = this.ex.to; }
    this.notesEl.textContent = "";
    for (const nt of st.notes) {
      const b = document.createElement("button");
      b.className = "note"; b.textContent = nt.t; b.dataset.m = nt.m;
      b.onpointerenter = () => { this.stopPlay(); if (nt.m >= 0) { this.choose(nt.m, performance.now()); this.wake(); } };
      b.onpointerleave = () => { if (!this.playing) { this.choose(-1, performance.now()); this.wake(); } };
      b.onclick = () => nt.m >= 0 && this.pull(nt.m === this.pulled ? -1 : nt.m);
      this.notesEl.appendChild(b);
    }
    $$(".dots i", this.card).forEach((e, k) => e.classList.toggle("on", k === i));
    $(".cap b", this.card).textContent = `Step ${i + 1} of ${n}: ${st.title}`;
    $(".cap span", this.card).textContent = st.caption;
    $(".prev", this.card).disabled = i === 0;
    $(".next", this.card).disabled = i === n - 1;
    this.paintState();
    this.wake();
  }
  // Which modules carry the one bright stroke, the read-out and the notes' state.
  paintState() {
    const st = this.f.steps[this.step];
    const bright = this.pulled >= 0 ? [this.pulled] : this.ch >= 0 ? [this.ch] : st.hl.length ? st.hl : this.A.mark >= 0 ? [this.A.mark] : [];
    this.P.forEach(P => {
      if (!P) return;
      const ms = P.p.m >= 0 ? [P.p.m] : P.p.link || [];
      P.g.classList.toggle("hi", ms.some(m => bright.includes(m)) && (P.p.m >= 0 || ms.every(m => bright.includes(m)) || this.ch < 0));
    });
    const m = this.pulled >= 0 ? this.pulled : this.ch;
    this.read.textContent = m >= 0 ? this.f.modules[m].title : st.title;
    this.read.classList.toggle("on", m >= 0);
    $$(".note", this.notesEl).forEach(b => b.classList.toggle("on", +b.dataset.m === m && m >= 0));
    $$(".comp-chip", this.card).forEach(c => c.classList.toggle("active", +c.dataset.m === this.pulled));
    $$(".step-tab", this.card).forEach((t, k) => t.classList.toggle("active", k === this.step));
    this.P.forEach(P => {
      if (!P) return;
      const ms = P.p.m >= 0 ? [P.p.m] : P.p.link || [];
      P.g.classList.toggle("ejected", this.pulled >= 0 && ms.includes(this.pulled));
    });
    const dossier = $(".dossier", this.card);
    dossier.hidden = this.pulled < 0;
    if (this.pulled >= 0) {
      const mod = this.f.modules[this.pulled];
      const data = getAcademicDossier(mod, this.f.title);
      $(".dossier-title", dossier).textContent = mod.title;
      $(".dossier-academic", dossier).textContent = data.academic;
      $(".dossier-industrial", dossier).textContent = data.industrial;
      $(".dossier-verification", dossier).textContent = data.verification;
    }
  }
  toggleExplode() {
    this.user = this.user ? 0 : 1;
    LF.tset(this.ex, this.f.steps[this.step].explode ? 0 : this.user ? 1 : this.A.rest, performance.now());
    $(".explode", this.card).textContent = this.user ? "⊙ Assemble" : "✣ Explode";
    this.wake();
  }
  pull(m) {
    const now = performance.now();
    this.pulled = m;
    this.M.forEach((M, j) => LF.tset(M.pull, j === m ? 1 : 0, now));
    this.paintState(); this.wake();
  }
  // The guided tour: each step in turn, touching the parts its notes name.
  togglePlay() { if (this.playing) return this.stopPlay(); this.playing = { at: performance.now() + 400, plan: this.plan(this.step === this.f.steps.length - 1 ? 0 : this.step) }; $(".play", this.card).textContent = "❚❚ Pause"; this.wake(); }
  plan(from) {
    const out = [];
    for (let s = from; s < this.f.steps.length; s++) {
      out.push(["step", s, 900]);
      const st = this.f.steps[s];
      let ms = st.notes.map(n => n.m).filter(m => m >= 0);
      if (!ms.length) ms = st.hl.length ? st.hl : this.A.tour;
      for (const m of [...new Set(ms)].slice(0, 3)) out.push(["touch", m, 1400]);
      out.push(["touch", -1, 700]);
    }
    return out;
  }
  stopPlay() { if (!this.playing) return; this.playing = null; $(".play", this.card).textContent = "▶ Tour"; }
  stop() { this.stopPlay(); this.choose(-1, performance.now()); }
  tick(now) {
    this.raf = 0;
    const dt = Math.min(0.05, Math.max(0, (now - this.last) / 1000));
    this.last = now;
    if (!this.visible) return;
    let moving = false;
    if (this.playing && now >= this.playing.at) {
      const a = this.playing.plan.shift();
      if (!a) this.stopPlay();
      else {
        if (a[0] === "step") this.go(a[1]); else { this.choose(a[1], now); }
        this.playing.at = now + a[2];
      }
    }
    // Paint order: assembled, or exploded once things are apart; a pulled module comes last.
    const st = this.f.steps[this.step];
    let order = (LF.tval(this.ex, now) > 0.5 && !st.explode ? st.orderX : st.order).slice();
    if (this.pulled >= 0) order = order.filter(i => this.P[i].p.m !== this.pulled).concat(order.filter(i => this.P[i].p.m === this.pulled));
    const key = order.join(",");
    if (key !== this.orderKey) { this.orderKey = key; this.order = order; for (const i of order) this.svg.appendChild(this.P[i].g); }
    const mo = this.M.map((_, j) => this.mod(j, now, false));
    const ambient = !LF.reduced() && this.f.parts.some(p => p && p.k === "t" && p.link);
    if (ambient) this.phase = (this.phase + dt * 0.35) % 1;
    this.P.forEach((P, i) => {
      if (!P) return;
      const p = P.p;
      for (const tw of [P.ox, P.oy, P.vis]) moving ||= !LF.tdone(tw, now);
      if (this.A.kind === "field") moving = LF.stepS(P.lift, dt) || moving;
      const ox = LF.tval(P.ox, now), oy = LF.tval(P.oy, now), vis = LF.tval(P.vis, now);
      let dx = ox, dy = oy, a = null, b = null;
      if (p.m >= 0) { dx += mo[p.m][0] + this.A.reach[0] * P.lift.x; dy += mo[p.m][1] + this.A.reach[1] * P.lift.x; }
      else if (p.link) { a = mo[p.link[0]]; b = mo[p.link[1]]; }
      P.g.style.opacity = vis;
      P.g.style.display = vis < 0.01 ? "none" : "";
      if (a && (Math.abs(a[0] - b[0]) > 0.05 || Math.abs(a[1] - b[1]) > 0.05)) {
        // A link whose modules are apart: re-stretch it between them.
        const s = p.k === "t"
          ? LF.track([p.a[0] + ox + a[0], p.a[1] + oy + a[1]], [p.b[0] + ox + b[0], p.b[1] + oy + b[1]], p.w)
          : LF.tube(p.p.map((v, k) => { const t = p.p.length > 2 ? Math.floor(k / 2) / (p.p.length / 2 - 1) : 0; return v + (k % 2 ? oy + a[1] + (b[1] - a[1]) * t : ox + a[0] + (b[0] - a[0]) * t); }), p.w);
        P.sil.setAttribute("d", LF.d(s, true)); P.g.style.transform = ""; P.stretched = true;
        if (p.k === "t") P.dots.forEach((e, k) => { const t = (k / 3 + this.phase) % 1; e.setAttribute("cx", (p.a[0] + ox + a[0] + (p.b[0] + b[0] - p.a[0] - a[0]) * t).toFixed(1)); e.setAttribute("cy", (p.a[1] + oy + a[1] + (p.b[1] + b[1] - p.a[1] - a[1]) * t).toFixed(1)); });
      } else {
        if (a) { dx += a[0]; dy += a[1]; }
        if (P.stretched) { P.sil.setAttribute("d", LF.d(p.s, true)); P.stretched = false; }
        const tr = `translate(${dx.toFixed(2)}px,${dy.toFixed(2)}px)`;
        if (tr !== P.at) { P.g.style.transform = tr; P.at = tr; }
        if (p.k === "t" && P.dots.length) P.dots.forEach((e, k) => { const t = (k / 3 + this.phase) % 1; e.setAttribute("cx", (p.a[0] + (p.b[0] - p.a[0]) * t).toFixed(1)); e.setAttribute("cy", (p.a[1] + (p.b[1] - p.a[1]) * t).toFixed(1)); });
      }
    });
    for (const M of this.M) for (const tw of [M.mx, M.my, M.lift, M.sx, M.sy, M.pull]) moving ||= !LF.tdone(tw, now);
    moving ||= !LF.tdone(this.ex, now);
    if (moving || ambient || this.playing) this.raf = requestAnimationFrame(t => this.tick(t));
  }
}
