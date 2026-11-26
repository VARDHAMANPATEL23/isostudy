//! Topic page: collapsible unit/topic sidebar | explainer with figure and pagination |
//! citation pane.

use super::{BODY, H1, H2, H3, LABEL, SMALL, Ui, button, citation_pane, disabled_button, iso_canvas};
use crate::state::State;
use isostudy_core::TopicStatus;
use rune::{El, ScrollSpec, col, el, row, text};

fn status_color(st: TopicStatus, ui: &Ui) -> rune::Color {
    match st {
        TopicStatus::Todo => ui.t.control_off,
        TopicStatus::Drafted => rune::tok::accent(3, ui.dark),
        TopicStatus::Scene => rune::tok::accent(0, ui.dark),
        TopicStatus::Verified => rune::tok::accent(2, ui.dark),
    }
}

fn sidebar(s: &State, ui: &Ui) -> El {
    let mut list = col().w_full().gap(2.0).padding(12.0);
    let Some(b) = s.bundle() else { return list };
    for u in &b.subject.units {
        let collapsed = s.collapsed_units.contains(&u.id);
        let uid = u.id.clone();
        list = list.child(
            row().key(format!("unit-{}", u.id))
                .role("button")
                .label(u.title.clone())
                .w_full()
                .gap(6.0)
                .py(6.0)
                .px(6.0)
                .radius(6.0)
                .hover(ui.t.hover)
                .child(text(if collapsed { "▸" } else { "▾" }).font(LABEL).color(ui.t.text_secondary))
                .child(text(u.title.clone()).font(LABEL).color(ui.t.text).wrap().grow(1.0).shrink())
                .on_press(move |s: &mut State| s.toggle_unit(&uid)),
        );
        if collapsed {
            continue;
        }
        for t in &u.topics {
            let current = s.route.topic.as_deref() == Some(t.id.as_str());
            let (unit, topic) = (u.id.clone(), t.id.clone());
            list = list.child(
                row().key(format!("nav-{}", t.id))
                    .role("button")
                    .label(t.title.clone())
                    .w_full()
                    .gap(8.0)
                    .py(5.0)
                    .pl(20.0)
                    .pr(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(if current { ui.t.press } else { rune::Color::TRANSPARENT })
                    .hover(ui.t.hover)
                    .child(el().size(7.0, 7.0).radius(3.5).fill(status_color(s.status_of(&t.id), ui)))
                    .child(text(t.title.clone()).font(SMALL).color(if current { ui.t.text } else { ui.t.text_secondary }).wrap().grow(1.0).shrink())
                    .on_press(move |s: &mut State| s.open_topic(&unit, &topic)),
            );
        }
    }
    col().key("sidebar").w(270.0).h_full().fill(ui.t.card).scroll(ScrollSpec { stick_bottom: false }).child(list)
}

fn paragraphs(body: &str, ui: &Ui) -> El {
    let mut c = col().w_full().gap(10.0);
    for p in body.split("\n\n").filter(|p| !p.trim().is_empty()) {
        c = c.child(text(p.trim().to_string()).font(BODY).color(ui.t.text).wrap().w_full());
    }
    c
}

fn cite_chip(id: &str, selected: bool, ui: &Ui) -> El {
    let key = id.to_string();
    el().key(format!("cite-chip-{id}"))
        .role("button")
        .label(format!("Source {id}"))
        .px(8.0)
        .py(3.0)
        .radius(6.0)
        .fill(if selected { ui.t.press } else { ui.t.control_off })
        .hover(ui.t.hover)
        .child(text(format!("↳ {id}")).font(SMALL).color(ui.t.text_secondary))
        .on_press(move |s: &mut State| s.select_cite(&key))
}

fn quiz(s: &State, items: &[isostudy_core::QuizItem], ui: &Ui) -> El {
    let (correct, answered, total) = s.quiz_score();
    let good = rune::tok::accent(2, ui.dark);
    let bad = rune::tok::accent(5, ui.dark);
    let mut head = row().w_full().gap(12.0).center_y()
        .child(text("Quick check").font(H2).color(ui.t.text).grow(1.0))
        .child(text(format!("{correct} / {total} correct")).font(LABEL).color(if answered == total && correct == total { good } else { ui.t.text_secondary }));
    if answered > 0 {
        head = head.child(button("quiz-reset", "Retry", ui, |s| s.reset_quiz()));
    }
    let mut c = col().key("quiz").w_full().gap(14.0).padding(16.0).radius(12.0).fill(ui.t.card).child(head);
    for (i, q) in items.iter().enumerate() {
        let picked = s.picks.get(&i).copied();
        let mut item = col().w_full().gap(6.0).child(text(format!("{}. {}", i + 1, q.prompt)).font(BODY).color(ui.t.text).wrap().w_full());
        for (j, opt) in q.options.iter().enumerate() {
            let (fill, mark) = match picked {
                Some(_) if j == q.answer => (good.alpha(0.28), "✓ "),
                Some(p) if p == j => (bad.alpha(0.28), "✗ "),
                _ => (ui.t.bg, ""),
            };
            let mut b = el().key(format!("quiz-{i}-{j}")).role("button").label(opt.clone()).w_full().px(12.0).py(8.0).radius(8.0).fill(fill)
                .child(text(format!("{mark}{opt}")).font(BODY).color(ui.t.text).wrap().w_full());
            if picked.is_none() {
                b = b.hover(ui.t.hover).focusable(true).on_press(move |s: &mut State| s.pick(i, j));
            }
            item = item.child(b);
        }
        if picked.is_some() && !q.explain.is_empty() {
            item = item.child(text(q.explain.clone()).font(SMALL).color(ui.t.text_secondary).wrap().w_full().pl(4.0));
        }
        c = c.child(item);
    }
    c
}

fn pagination(s: &State, ui: &Ui) -> El {
    let prev = if s.has_prev_topic() { button("topic-prev", "← Previous topic", ui, |s| s.prev_topic()) } else { disabled_button("topic-prev", "← Previous topic", ui) };
    let next = if s.has_next_topic() { button("topic-next", "Next topic →", ui, |s| s.next_topic()) } else { disabled_button("topic-next", "Next topic →", ui) };
    let order = s.topic_order();
    let here = order.iter().position(|(_, t, _)| Some(t.as_str()) == s.route.topic.as_deref()).map(|i| i + 1).unwrap_or(0);
    row().w_full().gap(12.0).center_y().pt(8.0)
        .child(prev)
        .child(el().grow(1.0).center().child(text(format!("{here} / {}", order.len())).font(SMALL).color(ui.t.text_secondary)))
        .child(next)
}

fn article(s: &State, ui: &Ui) -> El {
    let mut page = col().w_full().max_w(760.0).padding(32.0).gap(18.0);
    let Some(lt) = s.topic() else {
        let title = s.topic_order().into_iter().find(|(_, t, _)| Some(t.as_str()) == s.route.topic.as_deref()).map(|x| x.2).unwrap_or_default();
        let id = s.route.topic.clone().unwrap_or_default();
        return page
            .child(text(title).font(H1).color(ui.t.text).wrap().w_full())
            .child(text(format!("Not written yet. Agents: author topics/{id}.json (see AGENTS.md), then `isostudy validate`.")).font(BODY).color(ui.t.text_secondary).wrap().w_full())
            .child(pagination(s, ui));
    };
    let t = &lt.topic;
    page = page
        .child(text(t.title.clone()).font(H1).color(ui.t.text).wrap().w_full())
        .child(text(t.summary.clone()).font(BODY).color(ui.t.text_secondary).wrap().w_full());
    if let Some(scene) = &lt.scene {
        page = page.child(iso_canvas::view(s, scene, ui));
    }
    for (i, sec) in t.sections.iter().enumerate() {
        let mut block = col().key(format!("section-{i}")).w_full().gap(8.0)
            .child(text(sec.heading.clone()).font(H2).color(ui.t.text))
            .child(paragraphs(&sec.body, ui));
        for (j, c) in sec.charts.iter().enumerate() {
            block = block.child(super::chart::view(format!("chart-{i}-{j}"), c, ui));
        }
        if !sec.cites.is_empty() {
            let mut chips = row().gap(6.0).flex_wrap();
            for c in &sec.cites {
                chips = chips.child(cite_chip(c, s.selected_cite.as_deref() == Some(c), ui));
            }
            block = block.child(chips);
        }
        page = page.child(block);
    }
    if !t.key_points.is_empty() {
        let mut kp = col().w_full().gap(6.0).padding(16.0).radius(12.0).fill(ui.t.card)
            .child(text("Key points").font(H3).color(ui.t.text));
        for k in &t.key_points {
            kp = kp.child(text(format!("•  {k}")).font(BODY).color(ui.t.text).wrap().w_full());
        }
        page = page.child(kp);
    }
    if !t.questions.is_empty() {
        let mut qs = col().w_full().gap(10.0).child(text("Practice questions").font(H2).color(ui.t.text));
        for (i, q) in t.questions.iter().enumerate() {
            let marks = q.marks.map(|m| format!("  [{m} marks]")).unwrap_or_default();
            let mut item = col().key(format!("question-{i}")).w_full().gap(6.0)
                .child(text(format!("{}. {}{marks}", i + 1, q.prompt)).font(BODY).color(ui.t.text).wrap().w_full());
            if let Some(a) = &q.answer {
                let open = s.revealed.contains(&i);
                item = item.child(row().child(button(format!("answer-{i}"), if open { "Hide answer" } else { "Show answer" }, ui, move |s| s.toggle_answer(i))));
                if open {
                    item = item.child(paragraphs(a, ui).padding(14.0).radius(10.0).fill(ui.t.card));
                }
            }
            qs = qs.child(item);
        }
        page = page.child(qs);
    }
    if !t.quiz.is_empty() {
        page = page.child(quiz(s, &t.quiz, ui));
    }
    page.child(pagination(s, ui))
}

pub fn view(s: &State, ui: &Ui) -> El {
    let mut layout = row().key("study").w_full().h_full();
    if s.sidebar_open {
        layout = layout.child(sidebar(s, ui));
    }
    layout = layout.child(
        col().key("article").grow(1.0).shrink().h_full().items_center().scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(16.0).child(article(s, ui)),
    );
    if s.cite_pane_open {
        layout = layout.child(citation_pane::view(s, ui));
    }
    layout
}
