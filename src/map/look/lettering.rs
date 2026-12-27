use crate::ui::palette::Rgb;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lettering {
    pub ink: Rgb,
    pub around: Rgb,
    pub font: &'static str,
    pub times_the_size: f32,
    pub heaviest: f32,
    pub stands_out: StandsOut,
}

#[cfg(test)]
impl Lettering {
    pub fn is_legible(&self) -> bool {
        const LEAST_CONTRAST_OF_SMALL_LETTERS: f32 = 4.5;
        self.ink.contrast(self.around) >= LEAST_CONTRAST_OF_SMALL_LETTERS
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StandsOut {
    ByItsShadow,
    ByItsOutline,
    OnAPlate { edge: Edge, corner: f32, padding: f32, is_lifted: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    None,
    Line(Rgb),
    DrawnWithABrush(Rgb),
}
