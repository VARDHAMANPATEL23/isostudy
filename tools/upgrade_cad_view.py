import os

# 1. Update line.js
with open("crates/isostudy-export/assets/line.js", "r", encoding="utf-8") as f:
    line_js = f.read()

dossier_helper = """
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
"""

if "function getAcademicDossier" not in line_js:
    line_js = line_js.replace(
        "class LineFigure {", dossier_helper + "\nclass LineFigure {"
    )

# Update card.innerHTML
old_html = """    card.innerHTML = `<div class="fig-head"><span></span><div class="tools"><button class="play">▶ Tour</button>${f.modular ? '<button class="explode">✣ Explode</button>' : ""}</div></div>
      <div class="stage"><svg class="fig" viewBox="0 0 ${f.w} ${f.h}" role="img"></svg><div class="readout"></div></div>
      <div class="notes"></div>
      <div class="controls"><button class="prev">← Prev</button><span class="dots"></span><div class="cap"><b></b><span></span></div><button class="next">Next →</button></div>
      <div class="dossier" hidden><div><b></b><button class="redock">✕ Re-dock</button></div><p></p></div>
      <p class="hint">Touch a part to lift it · click to pull it out · E explodes · Esc re-docks · ←/→ steps</p>`;"""

new_html = """    card.innerHTML = `<div class="fig-head"><span class="fig-title"></span><div class="tools"><button class="play">▶ Tour</button>${f.modular ? '<button class="explode">✣ Explode</button>' : ""}</div></div>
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
      <p class="hint">Touch a part to lift it · click to eject and inspect · E explodes · Esc re-docks · ←/→ steps</p>`;"""

if old_html in line_js:
    line_js = line_js.replace(old_html, new_html)

# Add col class to part g
old_part_g = 'const g = mk("g", "lp", this.svg);'
new_part_g = """const g = mk("g", "lp col-" + (p.col !== undefined ? p.col : 0), this.svg);
      g.dataset.id = p.id || "";
      g.dataset.m = p.m !== undefined ? p.m : -1;"""
if old_part_g in line_js:
    line_js = line_js.replace(old_part_g, new_part_g)

# Populate tabs and chips in constructor
old_dots = """    const dots = $(".dots", card);
    f.steps.forEach((_, i) => { const e = document.createElement("i"); e.title = `Step ${i + 1}`; e.onclick = () => this.go(i); dots.appendChild(e); });"""

new_dots = """    const dots = $(".dots", card);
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
    }"""
if old_dots in line_js:
    line_js = line_js.replace(old_dots, new_dots)

# Update paintState
old_paint = """    const m = this.pulled >= 0 ? this.pulled : this.ch;
    this.read.textContent = m >= 0 ? this.f.modules[m].title : st.title;
    this.read.classList.toggle("on", m >= 0);
    $$(".note", this.notesEl).forEach(b => b.classList.toggle("on", +b.dataset.m === m && m >= 0));
    const dossier = $(".dossier", this.card);
    dossier.hidden = this.pulled < 0;
    if (this.pulled >= 0) { $("b", dossier).textContent = this.f.modules[this.pulled].title; $("p", dossier).textContent = this.f.modules[this.pulled].info || "A sub-assembly of this figure."; }"""

new_paint = """    const m = this.pulled >= 0 ? this.pulled : this.ch;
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
    }"""
if old_paint in line_js:
    line_js = line_js.replace(old_paint, new_paint)

with open("crates/isostudy-export/assets/line.js", "w", encoding="utf-8") as f:
    f.write(line_js)
print("Updated line.js successfully")

# 2. Update notes.css
with open("crates/isostudy-export/assets/notes.css", "r", encoding="utf-8") as f:
    notes_css = f.read()

# Replace .topic max-width
notes_css = notes_css.replace(
    ".topic{max-width:820px;margin:0 auto}", ".topic{max-width:1180px;margin:0 auto}"
)

# Add step-tabs, chips-bar, dossier, and color palette classes
css_addon = """
/* CAD Workbench Apparatus Styling */
.figure-card{margin:22px 0 14px;padding:18px 20px;border-radius:14px;background:#0d1117;border:1px solid #30363d;box-shadow:0 12px 36px rgba(0,0,0,0.35)}
:root[data-theme=light] .figure-card{background:#ffffff;border:1px solid #d0d7de;box-shadow:0 6px 20px rgba(0,0,0,0.06)}

.step-tabs{display:flex;gap:8px;flex-wrap:wrap;margin:4px 0 14px}
.step-tab{background:#161b22;border:1px solid #30363d;color:#8b949e;padding:6px 12px;border-radius:6px;font-size:12px;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;cursor:pointer;transition:all .2s ease}
.step-tab:hover{border-color:#58a6ff;color:#c9d1d9}
.step-tab.active{background:#1f6feb;border-color:#58a6ff;color:#ffffff;font-weight:600;box-shadow:0 0 10px rgba(56,189,248,0.35)}
:root[data-theme=light] .step-tab{background:#f6f8fa;border-color:#d0d7de;color:#57606a}
:root[data-theme=light] .step-tab.active{background:#0969da;border-color:#0969da;color:#ffffff}

.chips-bar{display:flex;gap:8px;flex-wrap:wrap;align-items:center;margin:12px 0 8px;padding:10px 14px;background:#161b22;border:1px solid #30363d;border-radius:10px}
:root[data-theme=light] .chips-bar{background:#f6f8fa;border-color:#d0d7de}
.chips-label{font-size:11px;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;color:#8b949e;letter-spacing:.05em;font-weight:700;white-space:nowrap}
.chips-list{display:flex;gap:6px;flex-wrap:wrap;flex:1}
.comp-chip{background:#0d1117;border:1px solid #30363d;color:#c9d1d9;padding:4px 10px;border-radius:6px;font-size:12px;cursor:pointer;transition:all .2s ease;display:inline-flex;align-items:center;gap:4px}
.comp-chip:hover{border-color:#58a6ff;color:#58a6ff;transform:translateY(-1px)}
.comp-chip.active{background:rgba(56,189,248,0.15);border-color:#58a6ff;color:#58a6ff;font-weight:600;box-shadow:0 0 8px rgba(88,166,255,0.3)}
:root[data-theme=light] .comp-chip{background:#ffffff;border-color:#d0d7de;color:#24292f}
:root[data-theme=light] .comp-chip.active{background:#ddf4ff;border-color:#0969da;color:#0969da}

.dossier{margin-top:14px;padding:16px 20px;border-radius:12px;border:1px solid #388bfd;background:#161b22;animation:dossierFade .3s cubic-bezier(.32,.72,0,1)}
:root[data-theme=light] .dossier{background:#f6f8fa;border-color:#0969da}
@keyframes dossierFade{from{opacity:0;transform:translateY(-6px)}to{opacity:1;transform:translateY(0)}}
.dossier-header{display:flex;justify-content:space-between;align-items:center;border-bottom:1px solid #30363d;padding-bottom:10px;margin-bottom:12px}
:root[data-theme=light] .dossier-header{border-bottom-color:#d0d7de}
.dossier-badge{font-size:10px;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;color:#58a6ff;background:rgba(56,189,248,0.12);border:1px solid rgba(56,189,248,0.3);padding:2px 8px;border-radius:4px;font-weight:700;letter-spacing:.06em}
.dossier-title{font-size:17px;font-weight:700;color:#f0f6fc;margin:4px 0 0}
:root[data-theme=light] .dossier-title{color:#1f2328}
.redock{background:#21262d;border:1px solid #30363d;color:#c9d1d9;padding:4px 12px;border-radius:6px;font-size:12px;cursor:pointer;transition:all .2s}
.redock:hover{background:#30363d;color:#f0f6fc}
.dossier-body{display:grid;grid-template-columns:repeat(auto-fit,minmax(280px,1fr));gap:14px}
.dossier-section{background:#0d1117;border:1px solid #21262d;border-radius:8px;padding:12px 14px}
:root[data-theme=light] .dossier-section{background:#ffffff;border-color:#d0d7de}
.dossier-section h4{font-size:11px;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;color:#58a6ff;letter-spacing:.05em;text-transform:uppercase;margin:0 0 6px;font-weight:700}
.dossier-section p{font-size:13.5px;line-height:1.5;color:#c9d1d9;margin:0}
:root[data-theme=light] .dossier-section p{color:#24292f}

.lf .fig{background:#090d16;cursor:default;border:1px solid #21262d;box-shadow:inset 0 0 40px rgba(0,0,0,0.5)}
:root[data-theme=light] .lf .fig{background:#f8fafc;border-color:#e2e8f0;box-shadow:none}
.lf .stage{background-image:radial-gradient(rgba(255,255,255,0.08) 1px,transparent 1px);background-size:24px 24px;border-radius:10px}
:root[data-theme=light] .lf .stage{background-image:radial-gradient(rgba(0,0,0,0.06) 1px,transparent 1px)}
.lf .fig path{fill:var(--lplate);stroke:var(--ledge);stroke-width:1.15;vector-effect:non-scaling-stroke;stroke-linejoin:round;stroke-linecap:round;transition:all .26s cubic-bezier(.5,0,.1,1)}
.lf .fig path.cr{fill:none;stroke:var(--llo)}
.lf .fig path.mk{fill:none}.lf .fig path.mk.lo{stroke:var(--llo)}.lf .fig path.mk.mid{stroke:var(--ledge)}.lf .fig path.mk.dash{stroke:var(--ledge);stroke-dasharray:1 3}

/* Palette color assignments */
.lf .fig .col-0 path.sil{stroke:#64748b;fill:rgba(100,116,139,0.06)}
.lf .fig .col-1 path.sil{stroke:#38bdf8;fill:rgba(56,189,248,0.12)}
.lf .fig .col-2 path.sil{stroke:#818cf8;fill:rgba(129,140,248,0.12)}
.lf .fig .col-3 path.sil{stroke:#c084fc;fill:rgba(192,132,252,0.12)}
.lf .fig .col-4 path.sil{stroke:#fbbf24;fill:rgba(251,191,36,0.12)}
.lf .fig .col-5 path.sil{stroke:#34d399;fill:rgba(52,211,153,0.12)}
.lf .fig .col-6 path.sil{stroke:#f87171;fill:rgba(248,113,113,0.12)}
.lf .fig .col-7 path.sil{stroke:#cbd5e1;fill:rgba(203,213,225,0.08)}

.lf .fig g.lp:hover path.sil{stroke-width:1.8;filter:drop-shadow(0 0 8px var(--acc))}
.lf .fig g.lp.hi path.sil{stroke:var(--hl);stroke-width:2.0;filter:drop-shadow(0 0 10px var(--acc))}
.lf .fig g.lp.ejected path.sil{stroke:#38bdf8;stroke-width:2.4;filter:drop-shadow(0 0 16px #38bdf8) brightness(1.35)}
"""

with open("crates/isostudy-export/assets/notes.css", "a", encoding="utf-8") as f:
    f.write(css_addon)
print("Updated notes.css successfully")
