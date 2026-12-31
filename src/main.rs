// SPDX-License-Identifier: GPL-3.0-only
//! COSMIC panel applet: one gauge per drive. Hover for the numbers, click to open the drive,
//! right-click for a menu of tools.

mod drives;
mod menu;
mod mounts;

use cosmic::app::{Core, Task};
use cosmic::applet::{menu_button, padded_control};
use cosmic::iced::{self, widget::{Column, Row}, window};
use cosmic::surface::{self, action::{app_popup, destroy_popup}, surface_task};
use cosmic::widget::{divider, icon, mouse_area, text};
use cosmic::Element;
use drives::Drive;
use std::{process::Command, time::Duration};

struct Gauge {
    core: Core,
    drives: Vec<Drive>,
    popup: Option<Popup>,
}

struct Popup {
    id: window::Id,
    drive: Drive,
    menu: Result<Vec<menu::Line>, String>,
}

#[derive(Debug, Clone)]
enum Msg {
    Tick,
    Scanned(Vec<Drive>),
    Open(String),
    Menu(usize),
    Run(menu::Entry),
    EditMenu,
    Closed(window::Id),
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

/// Starts a program and cleans up after it when it ends
fn start(cmd: &mut Command) {
    match cmd.spawn() {
        Ok(mut child) => { std::thread::spawn(move || child.wait()); }
        Err(e) => eprintln!("can't start {cmd:?}: {e}"),
    }
}

impl Gauge {
    fn close(&mut self) -> Task<Msg> {
        self.popup.take().map_or_else(Task::none, |p| surface_task(destroy_popup(p.id)))
    }

    fn open_menu(&mut self, index: usize) -> Task<Msg> {
        let Some(drive) = self.drives.get(index).cloned() else { return Task::none() };
        surface_task(app_popup::<Self>(
            |_| Default::default(),
            move |app: &mut Self| {
                let id = window::Id::unique();
                app.popup = Some(Popup { id, menu: menu::load(&drive), drive: drive.clone() });
                let mut s = app.core.applet.get_popup_settings(app.core.main_window_id().unwrap(), id, None, None, None);
                // Line the menu up with the gauge that was clicked
                let r = &mut s.positioner.anchor_rect;
                if app.core.applet.is_horizontal() { r.x += r.width * index as i32 } else { r.y += r.height * index as i32 }
                s
            },
            None,
        ))
    }
}

impl cosmic::Application for Gauge {
    type Message = Msg;
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    const APP_ID: &'static str = "com.alvarogil.CosmicAppletDriveGauge";

    fn init(core: Core, (): ()) -> (Self, Task<Msg>) {
        (Self { core, drives: Vec::new(), popup: None }, scan())
    }

    fn core(&self) -> &Core { &self.core }
    fn core_mut(&mut self) -> &mut Core { &mut self.core }
    fn style(&self) -> Option<iced::theme::Style> { Some(cosmic::applet::style()) }

    fn on_close_requested(&self, id: window::Id) -> Option<Msg> { Some(Msg::Closed(id)) }

    fn subscription(&self) -> iced::Subscription<Msg> {
        iced::time::every(Duration::from_secs(20)).map(|_| Msg::Tick)
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Tick => return scan(),
            Msg::Scanned(d) => self.drives = d,
            Msg::Open(path) => {
                start(Command::new("xdg-open").arg(path));
                return self.close();
            }
            Msg::Menu(i) => return if self.popup.is_some() { self.close() } else { self.open_menu(i) },
            Msg::Run(entry) => {
                start(&mut entry.command());
                return self.close();
            }
            Msg::EditMenu => {
                if let Some(file) = menu::file() { start(Command::new("xdg-open").arg(file)) }
                return self.close();
            }
            Msg::Closed(id) => if self.popup.as_ref().is_some_and(|p| p.id == id) { self.popup = None },
            Msg::Surface(a) => return cosmic::task::message(cosmic::Action::Surface(a)),
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Msg> {
        let line = line_color();
        let buttons = self.drives.iter().enumerate().map(|(i, d)| {
            let svg = gauge(d.percent(), d.path == "/", &line);
            let button = self.core.applet
                .icon_button_from_handle(icon::from_svg_bytes(svg.into_bytes()))
                .on_press_down(Msg::Open(d.path.clone()));
            Element::from(self.core.applet.applet_tooltip::<Msg>(
                mouse_area(button).on_right_release(Msg::Menu(i)), d.summary(), self.popup.is_some(), Msg::Surface, None))
        });
        let all: Element<'_, Msg> = if self.core.applet.is_horizontal() {
            Row::with_children(buttons).into()
        } else {
            Column::with_children(buttons).into()
        };
        self.core.applet.autosize_window(all).into()
    }

    fn view_window(&self, id: window::Id) -> Element<'_, Msg> {
        let Some(p) = self.popup.as_ref().filter(|p| p.id == id) else { return text::body("").into() };
        let line = || Element::from(padded_control(divider::horizontal::default()));
        let mut rows: Vec<Element<'_, Msg>> = vec![padded_control(text::caption(p.drive.summary())).into()];
        match &p.menu {
            Ok(lines) => rows.extend(lines.iter().map(|l| match l {
                menu::Line::Divider => line(),
                menu::Line::Entry(e) => menu_button(text::body(e.title.as_str())).on_press(Msg::Run(e.clone())).into(),
            })),
            Err(e) => rows.push(padded_control(text::body(e.as_str())).into()),
        }
        rows.push(line());
        rows.push(menu_button(text::body("Edit this menu…")).on_press(Msg::EditMenu).into());
        self.core.applet.popup_container(Column::with_children(rows).padding([8, 0])).into()
    }
}

fn main() -> iced::Result {
    // `--list` prints the drives and their menus, without opening anything
    if std::env::args().nth(1).as_deref() == Some("--list") {
        for d in drives::scan() {
            println!("{}", d.summary());
            match menu::load(&d) {
                Ok(lines) => lines.iter().for_each(|l| if let menu::Line::Entry(e) = l { println!("    {}: {}", e.title, e.run) }),
                Err(e) => println!("    {e}"),
            }
        }
        return Ok(());
    }
    cosmic::applet::run::<Gauge>(())
}
