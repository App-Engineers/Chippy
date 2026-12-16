mod app;

use iced::Application;
use app::ChippyApp;

fn main() -> iced::Result {
    ChippyApp::run(iced::Settings::default())
}
