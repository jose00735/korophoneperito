//! La ventana de korophoneperito: Servo dibuja la interfaz, `api` le contesta.
mod api;
mod motor;

use euclid::Scale;
use servo::{
    Code, Cursor, DevicePoint, EventLoopWaker, InputEvent, Key, KeyState, KeyboardEvent, Location, Modifiers, MouseButton, MouseButtonAction, MouseButtonEvent,
    MouseMoveEvent, NamedKey, RenderingContext, Servo, ServoBuilder, WebResourceLoad, WebView, WebViewBuilder, WebViewDelegate, WheelDelta, WheelEvent, WheelMode,
    WindowRenderingContext,
};
use std::cell::{Cell, RefCell};
use std::error::Error;
use std::rc::Rc;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton as WinitButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WinitKey, NamedKey as WinitNamed};
use winit::platform::wayland::WindowAttributesExtWayland;
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{CursorIcon, Window, WindowId};

/// Only exists inside this program: requests to it never reach the network.
pub const HOME: &str = "http://korophoneperito.invalid/";

pub enum Event {
    Wake,
    Reply(u64, api::Reply),
    /// For tests: runs a line in the interface.
    Script(String),
}

struct State {
    window: Window,
    servo: Servo,
    context: Rc<WindowRenderingContext>,
    webview: RefCell<Option<WebView>>,
    api: api::Api,
    mouse: Cell<DevicePoint>,
    keys: Cell<Modifiers>,
}

impl WebViewDelegate for State {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.window.request_redraw();
    }
    fn load_web_resource(&self, _: WebView, load: WebResourceLoad) {
        self.api.handle(load);
    }
    fn request_navigation(&self, _: WebView, request: servo::NavigationRequest) {
        if request.url.as_str().starts_with(HOME) { request.allow() } else { request.deny() }
    }
    fn show_console_message(&self, _: WebView, _: servo::ConsoleLogLevel, message: String) {
        eprintln!("interface: {message}");
    }
    fn notify_cursor_changed(&self, _: WebView, cursor: Cursor) {
        self.window.set_cursor(match cursor {
            Cursor::Pointer => CursorIcon::Pointer,
            Cursor::Text => CursorIcon::Text,
            Cursor::Grab => CursorIcon::Grab,
            Cursor::Grabbing => CursorIcon::Grabbing,
            Cursor::Move => CursorIcon::Move,
            Cursor::Crosshair => CursorIcon::Crosshair,
            Cursor::EwResize => CursorIcon::EwResize,
            Cursor::NotAllowed => CursorIcon::NotAllowed,
            _ => CursorIcon::Default,
        });
    }
}

struct App {
    proxy: EventLoopProxy<Event>,
    state: Option<Rc<State>>,
}

impl ApplicationHandler<Event> for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.state.is_none() {
            match self.open(events) {
                Ok(s) => self.state = Some(s),
                Err(e) => {
                    eprintln!("korophoneperito: {e}");
                    events.exit();
                }
            }
        }
    }
    fn user_event(&mut self, _: &ActiveEventLoop, event: Event) {
        let Some(s) = &self.state else { return };
        match event {
            Event::Wake => {}
            Event::Reply(id, reply) => s.api.finish(id, reply),
            Event::Script(js) => if let Some(v) = &*s.webview.borrow() {
                v.evaluate_javascript(js, |r| eprintln!("script: {r:?}"));
            },
        }
        s.servo.spin_event_loop();
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(s) = self.state.clone() else { return };
        let Some(view) = s.webview.borrow().clone() else { return };
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::RedrawRequested => {
                let _ = s.context.make_current();
                view.paint();
                s.context.present();
            }
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => view.resize(size),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => view.set_hidpi_scale_factor(Scale::new(scale_factor as f32)),
            WindowEvent::ModifiersChanged(m) => {
                let mut k = Modifiers::empty();
                for (on, flag) in [(m.state().control_key(), Modifiers::CONTROL), (m.state().shift_key(), Modifiers::SHIFT), (m.state().alt_key(), Modifiers::ALT), (m.state().super_key(), Modifiers::META)] {
                    k.set(flag, on);
                }
                s.keys.set(k);
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = DevicePoint::new(position.x as f32, position.y as f32);
                s.mouse.set(p);
                view.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(p.into())));
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    WinitButton::Left => MouseButton::Primary,
                    WinitButton::Right => MouseButton::Secondary,
                    _ => return,
                };
                let action = if state == ElementState::Pressed { MouseButtonAction::Down } else { MouseButtonAction::Up };
                view.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(action, button, s.mouse.get().into())));
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (x, y, mode) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x as f64 * 76.0, y as f64 * 76.0, WheelMode::DeltaLine),
                    MouseScrollDelta::PixelDelta(d) => (d.x, d.y, WheelMode::DeltaPixel),
                };
                view.notify_input_event(InputEvent::Wheel(WheelEvent::new(WheelDelta { x, y, z: 0.0, mode }, s.mouse.get().into(), s.keys.get())));
            }
            WindowEvent::KeyboardInput { event, .. } => if let Some(key) = key(&event.logical_key) {
                let state = if event.state == ElementState::Pressed { KeyState::Down } else { KeyState::Up };
                view.notify_input_event(InputEvent::Keyboard(KeyboardEvent::new_without_event(state, key, Code::Unidentified, Location::Standard, s.keys.get(), event.repeat, false)));
            },
            _ => {}
        }
        s.servo.spin_event_loop();
    }
}

impl App {
    fn open(&self, events: &ActiveEventLoop) -> Result<Rc<State>, Box<dyn Error>> {
        let attributes = Window::default_attributes().with_title("korophoneperito").with_name("korophoneperito", "korophoneperito")
            .with_inner_size(winit::dpi::LogicalSize::new(1120, 740)).with_min_inner_size(winit::dpi::LogicalSize::new(820, 560));
        let window = events.create_window(attributes)?;
        let context = WindowRenderingContext::new(events.display_handle()?, window.window_handle()?, window.inner_size()).map_err(|e| format!("no graphics: {e:?}"))?;
        let _ = context.make_current();
        let servo = ServoBuilder::default().event_loop_waker(Box::new(Waker(self.proxy.clone()))).build();
        let scale = window.scale_factor() as f32;
        let api = api::Api::new(self.proxy.clone());
        let s = Rc::new(State { window, servo, context: Rc::new(context), webview: RefCell::default(), api, mouse: Cell::default(), keys: Cell::new(Modifiers::empty()) });
        let view = WebViewBuilder::new(&s.servo, s.context.clone()).url(HOME.parse()?).hidpi_scale_factor(Scale::new(scale)).delegate(s.clone()).build();
        view.set_focused(true);
        view.show();
        *s.webview.borrow_mut() = Some(view);
        Ok(s)
    }
}

fn key(k: &WinitKey) -> Option<Key> {
    Some(match k {
        WinitKey::Character(c) => Key::Character(c.to_string()),
        WinitKey::Named(n) => Key::Named(match n {
            WinitNamed::Space => return Some(Key::Character(" ".into())),
            WinitNamed::ArrowLeft => NamedKey::ArrowLeft,
            WinitNamed::ArrowRight => NamedKey::ArrowRight,
            WinitNamed::ArrowUp => NamedKey::ArrowUp,
            WinitNamed::ArrowDown => NamedKey::ArrowDown,
            WinitNamed::Enter => NamedKey::Enter,
            WinitNamed::Escape => NamedKey::Escape,
            WinitNamed::Backspace => NamedKey::Backspace,
            WinitNamed::Delete => NamedKey::Delete,
            WinitNamed::Tab => NamedKey::Tab,
            WinitNamed::PageUp => NamedKey::PageUp,
            WinitNamed::PageDown => NamedKey::PageDown,
            WinitNamed::Home => NamedKey::Home,
            WinitNamed::End => NamedKey::End,
            WinitNamed::Shift => NamedKey::Shift,
            WinitNamed::Control => NamedKey::Control,
            _ => return None,
        }),
        _ => return None,
    })
}

#[derive(Clone)]
struct Waker(EventLoopProxy<Event>);
impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }
    fn wake(&self) {
        let _ = self.0.send_event(Event::Wake);
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    if std::env::args().any(|a| a == "--version") {
        println!("korophoneperito {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let events = EventLoop::<Event>::with_user_event().build()?;
    // Para las pruebas: un archivo con líneas «segundo javascript». El reloj arranca cuando el archivo aparece.
    if let Some(file) = std::env::var_os("KOROPERITO_GUION") {
        let proxy = events.create_proxy();
        std::thread::spawn(move || {
            let list = loop {
                if let Ok(s) = std::fs::read_to_string(&file) { break s }
                std::thread::sleep(std::time::Duration::from_millis(100));
            };
            let start = std::time::Instant::now();
            for (at, js) in list.lines().filter_map(|l| l.split_once(' ')) {
                std::thread::sleep(std::time::Duration::from_secs_f32(at.parse().unwrap_or(0.0)).saturating_sub(start.elapsed()));
                let _ = proxy.send_event(Event::Script(js.into()));
            }
        });
    }
    let mut app = App { proxy: events.create_proxy(), state: None };
    events.run_app(&mut app)?;
    // Servo's own threads are still running, and the usual way out clears things away under them: that crashed
    // each time the window was closed. There is nothing left to save here.
    unsafe extern "C" {
        fn _exit(code: i32) -> !;
    }
    unsafe { _exit(0) }
}
