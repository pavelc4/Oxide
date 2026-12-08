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
    next_info: Instant,
    next_performance: Instant,
    next_logs: Instant,
    active_serial: Option<String>,
    active_page: ui::Page,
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
            next_info: Instant::now(),
            next_performance: Instant::now(),
            next_logs: Instant::now(),
            active_serial: None,
            active_page: ui::Page::Devices,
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

    fn refresh_page(&mut self) {
        if self.state.selected.is_none() {
            return;
        }
        match self.view.page {
            ui::Page::Apps => self.dispatch(self.view.apps.refresh_command()),
            ui::Page::Files => self.dispatch(self.view.files.refresh_command()),
            ui::Page::Process => self.dispatch(Command::Processes),
            _ => (),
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
        if self.active_serial != self.state.selected {
            self.active_serial.clone_from(&self.state.selected);
            self.next_info = now;
            self.next_performance = now;
            self.next_logs = now;
            self.view.apps.reset_device();
            self.view.files.reset_device();
            self.view.process.reset_device();
            self.view.confirmation = None;
            self.refresh_page();
        }
        if self.active_page != self.view.page {
            self.active_page = self.view.page;
            self.refresh_page();
            self.next_logs = now;
        }
        if self.state.selected.is_some()
            && self.view.page == ui::Page::Logcat
            && !self.view.logcat.paused
            && now >= self.next_logs
        {
            self.dispatch(Command::Logs);
            self.next_logs = now + Duration::from_secs(2);
        }
        if self.state.selected.is_some() && self.view.page == ui::Page::Devices {
            if now >= self.next_info {
                self.dispatch(Command::Info);
                self.next_info = now + Duration::from_secs(10);
            }
            if now >= self.next_performance {
                self.dispatch(Command::Performance);
                self.next_performance = now + Duration::from_millis(1500);
            }
        }
        ui::theme::Palette::new(self.view.light).apply(root.ctx(), self.view.light);
        for command in self.view.show(root, &mut self.state) {
            self.dispatch(command);
        }
        root.ctx().request_repaint_after(Duration::from_millis(500));
    }
}
