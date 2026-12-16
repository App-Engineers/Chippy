mod app;

use app::ChippyApp;
use iced::multi_window::Application;

fn main() -> iced::Result {
    let mut settings = iced::Settings::default();
    settings.window.size = iced::Size::new(1120.0, 760.0);
    settings.window.icon = app_icon();
    ChippyApp::run(settings)
}

fn app_icon() -> Option<iced::window::Icon> {
    use resvg::usvg::TreeParsing;

    const SIZE: u32 = 64;
    let svg = include_bytes!("../../assets/icon/chippy_cookie.svg");
    let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(SIZE, SIZE)?;
    pixmap.fill(resvg::tiny_skia::Color::from_rgba8(244, 236, 221, 255));

    let scale = SIZE as f32 / tree.size().width();
    tree.render(
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );

    iced::window::icon::from_rgba(pixmap.data().to_vec(), SIZE, SIZE).ok()
}
