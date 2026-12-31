// SPDX-License-Identifier: GPL-3.0-only
//! COSMIC panel applet: one gauge per drive. Hover for the numbers, click to open the drive.

mod drives;
mod mounts;

use cosmic::app::{Core, Task};
use cosmic::iced::{self, widget::{Column, Row}};
use cosmic::widget::icon;
use cosmic::{Element, surface};
use drives::Drive;
use std::{process::Command, time::Duration};

struct Gauge {
    core: Core,
    drives: Vec<Drive>,
}

#[derive(Debug, Clone)]
enum Msg {
    Tick,
    Scanned(Vec<Drive>),
    Open(String),
    Surface(surface::Action<Msg>),
}

fn scan() -> Task<Msg> {
    Task::perform(
        async { tokio::task::spawn_blocking(drives::scan).await.unwrap_or_default() },
        |d| cosmic::Action::App(Msg::Scanned(d)),
    )
}

/// A drive that fills up from the bottom: blue, amber from 80%, red from 90%. The system drive has a small triangle on top.
fn gauge(percent: u8, system: bool, line: &str) -> String {
    let color = match percent { 90.. => "#e01b24", 80.. => "#f57900", _ => "#3584e4" };
    let h = 18.0 * f32::from(percent.min(100)) / 100.0;
    let y = 28.0 - h;
    let mark = if system {
        format!(r#"<path d="M16 3.6 L18.8 8 H13.2 Z" fill="{line}"/>"#)
    } else {
        format!(r#"<rect x="12" y="5.2" width="8" height="1.8" fill="{line}"/>"#)
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect x="6" y="2" width="20" height="28" fill="none" stroke="{line}" stroke-width="2"/>{mark}<rect x="9" y="10" width="14" height="18" fill="{line}" fill-opacity="0.15"/><rect x="9" y="{y:.2}" width="14" height="{h:.2}" fill="{color}"/></svg>"#
    )
}

fn line_color() -> String {
    let c = cosmic::theme::active().cosmic().on_bg_color();
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c.red), b(c.green), b(c.blue))
}

impl cosmic::Application for Gauge {
    type Message = Msg;
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    const APP_ID: &'static str = "com.alvarogil.CosmicAppletDriveGauge";

    fn init(core: Core, (): ()) -> (Self, Task<Msg>) {
        (Self { core, drives: Vec::new() }, scan())
    }

    fn core(&self) -> &Core { &self.core }
    fn core_mut(&mut self) -> &mut Core { &mut self.core }
    fn style(&self) -> Option<iced::theme::Style> { Some(cosmic::applet::style()) }

    fn subscription(&self) -> iced::Subscription<Msg> {
        iced::time::every(Duration::from_secs(20)).map(|_| Msg::Tick)
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Tick => return scan(),
            Msg::Scanned(d) => self.drives = d,
            Msg::Open(path) => match Command::new("xdg-open").arg(&path).spawn() {
                Ok(mut child) => { std::thread::spawn(move || child.wait()); }
                Err(e) => eprintln!("can't open {path}: {e}"),
            },
            Msg::Surface(a) => return cosmic::task::message(cosmic::Action::Surface(a)),
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Msg> {
        let line = line_color();
        let buttons = self.drives.iter().map(|d| {
            let svg = gauge(d.percent(), d.path == "/", &line);
            let button = self.core.applet
                .icon_button_from_handle(icon::from_svg_bytes(svg.into_bytes()))
                .on_press_down(Msg::Open(d.path.clone()));
            Element::from(self.core.applet.applet_tooltip::<Msg>(button, d.summary(), false, Msg::Surface, None))
        });
        let all: Element<'_, Msg> = if self.core.applet.is_horizontal() {
            Row::with_children(buttons).into()
        } else {
            Column::with_children(buttons).into()
        };
        self.core.applet.autosize_window(all).into()
    }
}

fn main() -> iced::Result {
    // `--list` prints what the applet sees, without opening anything
    if std::env::args().nth(1).as_deref() == Some("--list") {
        drives::scan().iter().for_each(|d| println!("{}", d.summary()));
        return Ok(());
    }
    cosmic::applet::run::<Gauge>(())
}
