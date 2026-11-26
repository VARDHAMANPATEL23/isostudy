# isostudy

An offline exam-prep studio: your syllabus, notes, slides and scans become a paginated study
app where each topic has a plain-language explainer, citations back to the exact page or slide,
practice questions, and an **interactive isometric figure** you step through.

- **GPU-rendered GUI** in Rust with [Rune](https://github.com/anomalyco/rune): native window,
  or the same app compiled to WebAssembly.
- **Offline**: no accounts, no network, no AI inside the app. Everything is files on disk.
- **Bring your own author**: topic explainers and figures are plain JSON, written by you or by
  a coding agent in your editor. `AGENTS.md` is the playbook agents follow, so you can hand
  work between agents mid-subject without losing state.

## Setup & Installation

Clone the repository and run the setup script to check system requirements, fetch upstream
developer skills, and compile the workspace:

### Linux / macOS:

```sh
./setup.sh              # full setup: checks prerequisites, fetches skills, compiles crates
./setup.sh --doctor     # setup and system dependency check only
./setup.sh --skills     # clone or update upstream developer skills (.agents/skills/)
```

### Windows (Command Prompt or PowerShell):

```cmd
setup.bat               REM full setup: checks prerequisites, fetches skills, compiles crates
setup.bat --doctor      REM setup and system dependency check only
setup.bat --skills      REM clone or update upstream developer skills (.agents\skills\)
```

Needs Rust ([rustup.rs](https://rustup.rs)); on Linux also `libxkbcommon-dev libwayland-dev`.
Optional: `fzf` (nicer file picking), `poppler-utils` (difficult PDFs), `ffmpeg` (video export).

## Quick start

### Interactive TUI Studio:

**Linux / macOS:**

```sh
./isostudy.sh
```

**Windows:**

```cmd
isostudy.bat
```

The interactive studio gives you a refined keyboard-driven TUI menu: study a subject, open its
offline 3D CAD notes, create a subject, import materials (with safe credential filtering),
ingest, check progress, validate and export.

### CLI Direct Commands:

```sh
# Linux / macOS
./isostudy.sh study <subject>   # straight into the native GPU app
./isostudy.sh notes <subject>   # open offline notes in default browser
./isostudy.sh doctor            # run system diagnostics
./isostudy.sh build             # build / update the native app

# Windows
isostudy.bat study <subject>    # straight into the native GPU app
isostudy.bat notes <subject>    # open offline notes in default browser
isostudy.bat doctor             # run system diagnostics
isostudy.bat build              # build / update the native app
```

For development, the binary is also usable directly:

```sh
cargo run --no-default-features -- --workspace examples validate demo-subject   # CLI only
cargo run -- --workspace examples --subject demo-subject                        # GUI
```

## Your own subject

```sh
isostudy init os                                   # workspace/os/{syllabus,materials,extracted,topics,dist}
isostudy import os --syllabus syllabus.pdf
isostudy import os unit1.pdf lecture3.pptx board.jpg
isostudy ingest os [--figures]                     # page/slide-indexed text + citation ids → extracted/
# author topics/<topic-id>.json and .scene.json (see AGENTS.md and examples/demo-subject)
isostudy validate os                               # schema + geometry audit
isostudy progress os                               # readiness per topic
isostudy                                            # study
```

The workspace defaults to `./workspace` (`--workspace DIR` or `ISOSTUDY_WORKSPACE`).

| Input                 | What ingest extracts                                                                                               |
| --------------------- | ------------------------------------------------------------------------------------------------------------------ |
| PDF                   | text per page (`pdf-extract`, falling back to poppler `pdftotext`); figures with `--figures` (poppler `pdfimages`) |
| PPTX                  | text per slide plus speaker notes                                                                                  |
| PNG / JPEG / WebP     | dimensions, and text from an OCR sidecar (`photo.jpg.md`) if you add one                                           |
| TXT / MD              | whole file                                                                                                         |
| Syllabus (TXT/MD/PDF) | `subject.json`: units (`UNIT I`, `Module 2`, …) → topics (only created if missing)                                 |

Citation ids are deterministic (`materials/Unit 1 Notes.pdf` page 3 → `unit-1-notes-p3`), so
re-ingesting never breaks existing topic files.

## Figures

A figure (`*.scene.json`) is a small machine built from solids (`box`, `cylinder`, `lathe`,
`tube`, `arrow`), grouped into **modules**, with callouts and steps. Modules are what make it
interactive: explode the figure and every module separates on a spring; click any module to
pull it out and read what it is; it re-seats exactly where it was. Cables and pipes between
modules (`link` parts) stretch while they are apart.

```json
{ "id": "von-neumann", "title": "Stored-program machine",
  "modules": [ { "id": "cpu", "title": "CPU", "info": "Fetches and executes instructions." },
               { "id": "mem", "title": "Memory", "info": "Holds code and data." } ],
  "parts": [ { "id": "cpu-box", "module": "cpu", "shape": { "kind": "box", "min": [1,1.5,0.5], "size": [3,3,1.2] } },
             { "id": "mem-box", "module": "mem", "shape": { "kind": "box", "min": [6,1,0.5], "size": [3,4,1.2] } },
             { "bus", "link": ["cpu", "mem"], "shape": { "kind": "tube", "path": [[4,3,1],[6,3,1]], "radius": 0.15 } } ],
  "callouts": [ { "id": "c-cpu", "anchor": [2.5,3,1.7], "text": "CPU", "part": "cpu-box" } ],
  "steps": [ { "title": "The machine", "callouts": ["c-cpu"] },
             { "title": "Take it apart", "explode": true },
             { "title": "The CPU", "pull": "cpu" } ] }
```

Writing these by hand gets tedious; `tools/isokit.py` builds them from short Python scripts
with stock components (servers, monitors, documents, databases, people, lamps, gauges…).

`isostudy-iso` projects with the same camera as the anatomy skill's kit (vendored in
`.agents/skills/anatomy/`; 45° azimuth, 30° elevation), sorts parts with a topological
painter's order, shades faces in four tones, places labels clear of each other, and moves
everything on analytic springs. `isostudy validate` audits every step assembled and exploded:
interpenetrating parts, modules that still collide when exploded, overlapping or clipped
labels, and callout pins hidden behind other parts.

In the app: ←/→ steps, Space play, E explode/assemble, click a module to pull it out, Esc
re-docks, `[` / `]` previous/next topic. Topics can carry a multiple-choice `quiz` and model
answers for practice questions.

### Two styles

Set `"style": "line"` on a scene to draw it the Hairline way: rounded solids in one stroke, a
single highlight, flows as tracks with travelling dots, and names in a read-out beside the
figure rather than labels on it. An `"answer"` makes it respond to the pointer (`lift`: the
touched module rises and its neighbours lean away; `field`: parts rise near the pointer) and
sets its resting composition and its guided tour. Both the notes page and the desktop app draw
both styles. To compare two versions of figures side by side:

```sh
isostudy --workspace examples export compare demo-subject/unit-1-topic-1 -o compare.html
```

## Headless renders (for checking work without a window)

Debug builds take Rune's agent tooling flags:

```sh
isostudy --subject os --route '#/unit-2/topic-1/step-2' --snap out.png [--size 1360x860] [--scene light]
isostudy --subject os --route '#/unit-2/topic-1' --tree tree.json        # element tree
isostudy scene-svg workspace/os/topics/unit-2-topic-1.scene.json --step 2 # no GPU at all
tools/sheet.sh workspace/os/topics/unit-2-topic-1.scene.json sheet.png     # every step, side by side
```

Release builds need `--features tooling` for these.

## Exports

```sh
isostudy export web os            # workspace/os/dist/: notes.html, sources/, and the WASM app
isostudy export web os --no-wasm  # notes.html + sources/ only
isostudy export video os --route '#/unit-1/topic-1'   # MP4 walkthrough of the scene's steps
```

- `notes.html` is one static page that opens from `file://` on any device: light/dark,
  searchable, with the same interactive figures (steps, explode, pull-out) and quizzes.
- The WASM app needs the `wasm32-unknown-unknown` target, the `wasm-bindgen` CLI matching
  `Cargo.lock`, a WebGPU browser, and a local server: `python3 -m http.server -d dist`.
- Video uses Rune's `--script … --video` (FFmpeg on `PATH`), falling back to frames + FFmpeg.

## Crates

| Crate             | Role                                                                                              |
| ----------------- | ------------------------------------------------------------------------------------------------- |
| `isostudy-core`   | schema (`Subject`, `Topic`, `Citation`, `SceneManifest`), file index, validation, `PROGRESS.json` |
| `isostudy-ingest` | syllabus parser, PDF/PPTX/image extractors, citation linker                                       |
| `isostudy-iso`    | projection, primitives, painter's order, springs, audit, SVG backend (no GPU)                     |
| `isostudy-export` | web bundle, static notes, video                                                                   |
| `isostudy-app`    | Rune GUI (native + WASM) and the `isostudy` CLI                                                   |

`cargo test --workspace --no-default-features` runs everything that doesn't need a GPU.

## Attributions & Upstream Developer Skills

Rather than tracking external skill source repositories directly in git commits, upstream skills are fetched on-demand into `.agents/skills/` via `./setup.sh --skills` (or `setup.bat --skills` on Windows):

- **[Anatomy](https://github.com/wheresryan22/anatomy)** by **Ryan ([@wheresryan22](https://github.com/wheresryan22))**  
  _Website & Gallery_: [skills.wheresryan.sh/anatomy](https://skills.wheresryan.sh/anatomy) · _License_: MIT  
  _Role_: The isometric math in `isostudy-iso` (45° azimuth, 30° elevation projection, topological painter's order, four-tone shading, spring kinematics, and modular assembly decomposition) is based directly on the design patterns and geometry algorithms created in the Anatomy skill.

- **[Hairline](https://github.com/lucasmarkes/hairline)** by **Lucas Markes ([@lucasmarkes](https://github.com/lucasmarkes))**  
  _License_: MIT  
  _Role_: Inspires isostudy's single-stroke rounded isometric line aesthetic, dynamic pointer-reactive gestures (`lift` and `field`), step phase tabs, and integrated engineering read-outs.

## Status

Early. Known gaps: citations show extracted text, not a rendered PDF page; the WASM build
always opens on the dashboard (it doesn't read the URL hash yet; `notes.html` does); there's
no in-app file picker (use `isostudy import`); legacy `.ppt` must be re-saved as `.pptx`; in
`notes.html`, link cables fade out while modules are apart instead of stretching.

## License

MIT License. See [LICENSE](LICENSE) for details.  
Upstream developer skills installed via `./setup.sh` or `setup.bat` retain their respective MIT licenses (© Ryan for Anatomy, © Lucas Markes for Hairline).
