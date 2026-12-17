mod app;

use app::ChippyApp;
use iced::multi_window::Application;

fn main() -> iced::Result {
    let mut settings = iced::Settings::default();
    settings.window.size = iced::Size::new(1120.0, 760.0);
    ChippyApp::run(settings)
}