use crate::ui::design::{PixelsPerPoint, classic};
use crate::ui::widget::Widget;
use rune::El;

pub fn view(widget: &Widget, size: [f32; 2], pixels_per_point: PixelsPerPoint) -> El {
    (classic::DESIGN.widget)(widget, size, pixels_per_point)
}
