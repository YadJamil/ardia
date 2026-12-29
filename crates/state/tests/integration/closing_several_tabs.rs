use crate::common::{World, check_invariants, counted};
use state::actions::{Action, Outcome};
use state::ids::{TabId, WindowId};
use state::settings::AfterClosingTab;

const TABS: usize = 5;

fn world(after: AfterClosingTab) -> (World, WindowId, Vec<TabId>) {
    let mut w = World::new();
    w.set_setting("afterClosingTab", after);
    let win = w.open();
    let blank = w.order(&win)[0].clone();
    let tabs: Vec<TabId> = (0..TABS)
        .map(|n| w.open_tab(&win, &format!("https://{n}.example/")))
        .collect();
    w.close(&[&blank]);
    assert_eq!(w.order(&win), tabs);
    (w, win, tabs)
}

fn close(after: AfterClosingTab, shown: usize, closed: &[usize]) -> (usize, Outcome) {
    let (mut w, win, tabs) = world(after);
    w.act(Action::ActivateTab {
        tab: tabs[shown].clone(),
    });
    let closing: Vec<&TabId> = closed.iter().map(|n| &tabs[*n]).collect();
    let outcome = w.close(&closing);
    check_invariants(&w.state);
    let next = w.active(&win);
    let next = tabs.iter().position(|t| *t == next).expect("a listed tab");
    (next, outcome)
}

#[test]
fn tab_below_skips_a_tab_between_the_closed_ones() {
    let (next, outcome) = close(AfterClosingTab::TabBelow, 0, &[0, 2]);
    assert_eq!(next, 3);
    assert_eq!(counted(&outcome.counts, "close_activated_tab_below"), 1);
}

#[test]
fn tab_above_skips_a_tab_between_the_closed_ones() {
    let (next, outcome) = close(AfterClosingTab::TabAbove, 3, &[1, 3]);
    assert_eq!(next, 0);
    assert_eq!(counted(&outcome.counts, "close_activated_tab_above"), 1);
}

#[test]
fn a_tab_between_the_closed_ones_is_a_fallback() {
    let (next, outcome) = close(AfterClosingTab::TabBelow, 2, &[2, 4]);
    assert_eq!(next, 3);
    assert_eq!(counted(&outcome.counts, "close_tab_below_fallbacks"), 1);
    assert_eq!(counted(&outcome.counts, "close_activated_tab_below"), 0);

    let (next, outcome) = close(AfterClosingTab::TabAbove, 2, &[0, 2]);
    assert_eq!(next, 1);
    assert_eq!(counted(&outcome.counts, "close_tab_above_fallbacks"), 1);
    assert_eq!(counted(&outcome.counts, "close_activated_tab_above"), 0);
}

#[test]
fn a_folder_with_a_tab_left_still_keeps_the_pick() {
    let (mut w, win, tabs) = world(AfterClosingTab::TabBelow);
    w.act(Action::GroupTabs {
        tabs: tabs[..2].to_vec(),
        name: "G".into(),
        pinned: false,
    });
    w.act(Action::ActivateTab {
        tab: tabs[0].clone(),
    });
    w.close(&[&tabs[0], &tabs[2]]);
    assert_eq!(w.active(&win), tabs[1]);
    check_invariants(&w.state);
}

#[test]
fn every_selection_picks_past_its_outermost_closed_tab() {
    for shown in 0..TABS {
        for mask in 1..(1usize << TABS) - 1 {
            if mask & (1 << shown) == 0 {
                continue;
            }
            let (closed, left): (Vec<usize>, Vec<usize>) =
                (0..TABS).partition(|n| mask & (1 << n) != 0);
            let (top, bottom) = (closed[0], closed[closed.len() - 1]);
            let below = left.iter().find(|n| **n > bottom).or(left.last());
            let above = left.iter().rfind(|n| **n < top).or(left.first());
            for (after, expected) in [
                (AfterClosingTab::TabBelow, below),
                (AfterClosingTab::TabAbove, above),
            ] {
                assert_eq!(
                    Some(&close(after, shown, &closed).0),
                    expected,
                    "{after:?}: closing {closed:?} with {shown} shown"
                );
            }
        }
    }
}
