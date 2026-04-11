use alloc::{string::ToString, vec};
use embedded_graphics::{
    mono_font::jis_x0201::FONT_10X20,
    pixelcolor::Rgb565,
    prelude::{RgbColor, WebColors},
};

use crate::{
    cardputer::SVDisplay,
    view::view_node::{Direction, ViewNode},
};

pub mod view_node;

pub struct View {
    root: ViewNode,
}

impl View {
    pub fn new() -> Self {
        let root = ViewNode::builder()
            .direction(Direction::Row)
            .children(vec![
                // Side Panel
                ViewNode::builder().background_color(Rgb565::RED).build(),
                // Main APP
                ViewNode::builder().background_color(Rgb565::GREEN).build(),
                ViewNode::builder().background_color(Rgb565::BLUE).build(),
            ])
            .build();

        View { root }
    }

    pub fn draw(&self, display: &mut SVDisplay) {
        self.root.render_tree(display);
    }
}
