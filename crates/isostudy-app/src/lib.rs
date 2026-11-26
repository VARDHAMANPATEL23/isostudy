//! isostudy app library: shared by the native binary (`main.rs`) and the WASM bundle
//! (this file's `start`).

pub mod router;
pub mod state;
#[cfg(feature = "gui")]
pub mod views;

#[cfg(feature = "gui")]
pub fn spec() -> rune::AppSpec<state::State> {
    rune::AppSpec {
        // `--scene NAME` for headless renders.
        scenes: &[
            ("dark", |s| s.dark = Some(true)),
            ("light", |s| s.dark = Some(false)),
            ("focus", |s| {
                s.sidebar_open = false;
                s.cite_pane_open = false;
            }),
            ("last-step", |s| {
                let n = s.step_count();
                s.go(router::Route { step: Some(n.saturating_sub(1)), ..s.route.clone() });
            }),
        ],
        min_size: Some((960.0, 620.0)),
        poll: Some(views::poll),
        on_key: Some(views::on_key),
        ..rune::AppSpec::new("isostudy", (1360.0, 860.0), state::State::init, views::view)
    }
}

/// Opens the window (or runs Rune's headless tooling when `--snap`/`--video`/… are passed).
#[cfg(feature = "gui")]
pub fn run_gui() {
    rune::run(spec());
}

#[cfg(all(target_arch = "wasm32", feature = "gui"))]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    let _ = state::LAUNCH.set(state::Launch::default());
    run_gui();
}
