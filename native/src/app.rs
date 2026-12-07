use crate::{
    jobs::{Command, Event, Jobs},
    state::AppState,
    ui::{self, View},
};
use eframe::egui;
use std::time::{Duration, Instant};

pub struct OxideApp {
    state: AppState,
    view: View,
    jobs: Jobs,
    next_discovery: Instant,
}

impl OxideApp {
    pub fn new(ctx: &egui::Context) -> Result<Self, std::io::Error> {
        ui::theme::install(ctx);
        let wake = ctx.clone();
        Ok(Self {
            state: AppState::default(),
            view: View::default(),
            jobs: Jobs::new(move || wake.request_repaint())?,
            next_discovery: Instant::now(),
        })
    }

    fn dispatch(&mut self, command: Command) {
        if let Some((stamp, command)) = self.state.request(command)
            && let Err(error) = self.jobs.submit(stamp.clone(), command)
        {
            self.state.apply(Event {
                stamp,
                result: Err(error),
            });
        }
    }
}

impl eframe::App for OxideApp {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        for event in self.jobs.drain() {
            self.state.apply(event);
        }
        let now = Instant::now();
        if now >= self.next_discovery {
            self.dispatch(Command::Devices);
            self.next_discovery = now + Duration::from_secs(3);
        }
        ui::theme::Palette::new(self.view.light).apply(root.ctx(), self.view.light);
        for command in self.view.show(root, &mut self.state) {
            self.dispatch(command);
        }
        root.ctx().request_repaint_after(
            self.next_discovery
                .saturating_duration_since(Instant::now()),
        );
    }
}
