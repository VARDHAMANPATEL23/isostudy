//! Source reference pane: every citation of the open topic; the selected one expands to its
//! extracted page/slide text with a link that opens the local file at that page.
//!
//! Rendering the PDF page itself (rasterised) is future work; for now the pane shows the
//! extracted text, which is what the explainer was written from.

use super::{H3, LABEL, SMALL, Ui};
use crate::state::State;
use isostudy_core::{Citation, Locator};
use rune::{El, ScrollSpec, col, el, text};

fn locator(l: Locator) -> String {
    match l {
        Locator::Page(n) => format!("page {n}"),
        Locator::Slide(n) => format!("slide {n}"),
        Locator::Image => "image".into(),
        Locator::File => "file".into(),
    }
}

fn link(s: &State, c: &Citation) -> String {
    match s.subject().and_then(|e| e.root.as_ref()) {
        // Native: absolute file URL (viewers honour #page=N for PDFs).
        Some(root) => format!("file://{}{}", root.join(&c.source).display(), c.locator.fragment()),
        // Web bundle: sources are copied next to index.html.
        None => format!("sources/{}{}", c.source, c.locator.fragment()),
    }
}

pub fn view(s: &State, ui: &Ui) -> El {
    let mut list = col().w_full().gap(8.0).padding(14.0).child(text("Sources").font(H3).color(ui.t.text));
    let cites: &[Citation] = s.topic().map(|t| t.topic.citations.as_slice()).unwrap_or(&[]);
    if cites.is_empty() {
        list = list.child(text("No citations on this topic.").font(SMALL).color(ui.t.text_secondary).wrap().w_full());
    }
    for c in cites {
        let selected = s.selected_cite.as_deref() == Some(c.id.as_str());
        let id = c.id.clone();
        let mut item = col()
            .key(format!("cite-{}", c.id))
            .w_full()
            .gap(4.0)
            .padding(10.0)
            .radius(10.0)
            .fill(if selected { ui.t.press } else { ui.t.bg })
            .child(
                el().role("button").label(format!("Source {}", c.id)).w_full()
                    .child(text(c.id.clone()).font(LABEL).color(ui.t.text))
                    .on_press(move |s: &mut State| s.select_cite(&id)),
            )
            .child(text(format!("{} · {}", c.source, locator(c.locator))).font(SMALL).color(ui.t.text_secondary).wrap().w_full());
        if selected {
            let body = s.cite_text.clone().or_else(|| c.excerpt.clone()).unwrap_or_else(|| "(no extracted text)".into());
            item = item
                .child(text(body).font(SMALL).color(ui.t.text).wrap().w_full().pt(6.0))
                .child(text("Open source ↗").font(LABEL).color(ui.accent).href(link(s, c)).pt(4.0));
        } else if let Some(x) = &c.excerpt {
            item = item.child(text(x.clone()).font(SMALL).color(ui.t.text_secondary).wrap().w_full());
        }
        list = list.child(item);
    }
    col().key("citations").w(300.0).h_full().fill(ui.t.card).scroll(ScrollSpec { stick_bottom: false }).child(list)
}
