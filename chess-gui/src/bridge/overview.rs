//! The progress page's half of the bridge.

use super::{ChartData, StatTile};
use super::{ChartPoint, Goal, MainWindow, Screen, Shared, Stats, refresh, since_1970};
use crate::overview::{Chart, Overview};
use crate::save::SAVE_DIR;
use chess_core::book;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::path::Path;
use std::rc::Rc;

/// Connects the page's callback. Its content only changes when it is opened.
pub(super) fn connect(ui: &MainWindow, state: &Shared) {
    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    ui.global::<Stats>().on_open(move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) else {
            return;
        };
        match book::openings() {
            Ok(book) => {
                let now = since_1970().as_secs();
                show(&ui, &Overview::read(&book, Path::new(SAVE_DIR), now));
                st.screen = Screen::Progress;
            }
            Err(e) => st.ctl.set_status(e.to_string()),
        }
        refresh(&ui, &st);
    });
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

fn show(ui: &MainWindow, o: &Overview) {
    let page = ui.global::<Stats>();
    let tiles = o.tiles.iter().map(|t| StatTile {
        value: t.value.clone().into(),
        label: t.label.into(),
    });
    page.set_tiles(model(tiles.collect()));
    page.set_rating(chart(&o.rating));
    page.set_accuracy(chart(&o.accuracy));
    let number = |n: u32| i32::try_from(n).unwrap_or(i32::MAX);
    let goals = o.achievements.iter().map(|a| Goal {
        title: a.title.into(),
        task: a.task.into(),
        done: number(a.done),
        goal: number(a.goal),
        reached: a.reached(),
    });
    page.set_goals(model(goals.collect()));
    page.set_warning(o.warning.clone().into());
}

fn chart(c: &Chart) -> ChartData {
    // Each point sits in the middle of its own strip, which reacts to the mouse.
    let count = c.points.len().max(1) as f32;
    let x = |i: usize| (i as f32 + 0.5) / count;
    let point = |x: f32, y: f32, text: &str| ChartPoint {
        x,
        y: 1.0 - y,
        text: text.into(),
    };
    let points = c.points.iter().enumerate();
    ChartData {
        points: model(points.map(|(i, (y, t))| point(x(i), *y, t)).collect()),
        ticks: model(c.ticks.iter().map(|(y, t)| point(0.0, *y, t)).collect()),
        latest: c.latest.clone().into(),
        from: c.from.clone().into(),
        to: if c.points.len() > 1 { &c.to } else { "" }.into(),
    }
}
