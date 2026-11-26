//! Subject overview: readiness per subject, validation issues, and how to import materials.

use super::{BODY, H1, H2, SMALL, Ui, button};
use crate::state::{State, SubjectEntry};
use isostudy_core::TopicStatus;
use rune::{El, ScrollSpec, col, el, row, text};

const BAR: f32 = 280.0;

fn card(e: &SubjectEntry, ui: &Ui) -> El {
    let id = e.id.clone();
    let mut c = col()
        .key(format!("subject-{}", e.id))
        .role("button")
        .label(e.title().to_string())
        .focusable(true)
        .w(BAR + 40.0)
        .padding(20.0)
        .gap(10.0)
        .radius(14.0)
        .fill(ui.t.card)
        .hover(ui.t.hover)
        .child(text(e.title().to_string()).font(H2).color(ui.t.text).wrap().w_full())
        .child(text(e.id.clone()).font(SMALL).color(ui.t.text_secondary));
    match (&e.bundle, &e.error) {
        (Some(b), _) => {
            let p = &b.progress;
            let ready = p.readiness();
            c = c
                .child(
                    el().w(BAR).h(6.0).radius(3.0).fill(ui.t.control_off)
                        .child(el().w((BAR * ready).max(6.0)).h(6.0).radius(3.0).fill(ui.accent)),
                )
                .child(text(format!("{:.0}% ready · {} topics", ready * 100.0, p.topics.len())).font(SMALL).color(ui.t.text_secondary));
            let counts: Vec<String> = TopicStatus::ALL.iter().map(|st| format!("{} {}", p.count(*st), st.as_str())).collect();
            c = c.child(text(counts.join(" · ")).font(SMALL).color(ui.t.text_secondary));
            if !e.issues.is_empty() {
                c = c.child(
                    text(format!("⚠ {} validation issue(s): run `isostudy validate {}`", e.issues.len(), e.id))
                        .font(SMALL)
                        .color(rune::tok::accent(4, ui.dark))
                        .wrap()
                        .w_full(),
                );
            }
            c.on_press(move |s: &mut State| s.open_subject(&id))
        }
        (None, Some(err)) => c.child(text(err.clone()).font(SMALL).color(ui.t.text_secondary).wrap().w_full()),
        (None, None) => c,
    }
}

pub fn view(s: &State, ui: &Ui) -> El {
    let mut grid = row().w_full().gap(16.0).flex_wrap();
    for e in &s.subjects {
        grid = grid.child(card(e, ui));
    }
    let empty = s.subjects.is_empty();
    let where_ = s.workspace.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "(embedded bundle)".into());
    let mut page = col()
        .w_full()
        .max_w(1100.0)
        .padding(32.0)
        .gap(20.0)
        .child(text("Subjects").font(H1).color(ui.t.text))
        .child(text(format!("Workspace: {where_}")).font(SMALL).color(ui.t.text_secondary));
    if empty {
        page = page.child(
            text("No subjects found. Run `isostudy init <subject-id>` or pass --workspace <dir>.")
                .font(BODY)
                .color(ui.t.text_secondary)
                .wrap()
                .w_full(),
        );
    }
    page = page.child(grid);
    if s.workspace.is_some() {
        let import = col()
            .w_full()
            .padding(20.0)
            .gap(8.0)
            .radius(14.0)
            .fill(ui.t.card)
            .child(text("Importing materials").font(H2).color(ui.t.text))
            .child(
                text("Put PDFs, PPTX decks and images in <subject>/materials/ and the syllabus in <subject>/syllabus/ (or `isostudy import <subject> FILES…`), then run `isostudy ingest <subject>`. Ingest writes page-indexed text and citation ids into extracted/ for agents to author topics from.")
                    .font(BODY)
                    .color(ui.t.text_secondary)
                    .wrap()
                    .w_full(),
            )
            .child(row().gap(8.0).child(button("reload", "Reload workspace", ui, |s| {
                s.reload();
                s.status = Some("Reloaded.".into());
            })));
        page = page.child(import);
    }
    if let Some(msg) = &s.status {
        page = page.child(text(msg.clone()).font(SMALL).color(ui.t.text_secondary));
    }
    col().key("dashboard").w_full().h_full().items_center().scroll(ScrollSpec { stick_bottom: false }).child(page)
}
