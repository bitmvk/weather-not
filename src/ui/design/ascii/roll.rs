use super::block::Block;
use super::paper::{Paper, Row};
use crate::ui::design::album::Album;
use rune::{El, col, el};

pub struct Roll<'a> {
    paper: Paper,
    album: &'a Album,
    key: &'static str,
    rows: usize,
    blocks: Vec<El>,
}

impl<'a> Roll<'a> {
    pub fn new(paper: Paper, album: &'a Album, key: &'static str) -> Roll<'a> {
        Roll { paper, album, key, rows: 0, blocks: Vec::new() }
    }

    pub fn rows(&self) -> Row {
        self.rows
    }

    pub fn skip(&mut self, rows: usize) {
        self.add(el(), rows);
    }

    pub fn add(&mut self, view: El, rows: usize) {
        self.rows += rows;
        self.blocks.push(view.w_full().h(self.paper.tall(rows)));
    }

    pub fn print(&mut self, block: Block) {
        self.print_with(block, |view| view);
    }

    pub fn print_with(&mut self, block: Block, finish: impl FnOnce(El) -> El) {
        let rows = block.rows();
        let name = format!("{} {}", self.key, self.blocks.len());
        self.add(finish(block.print(self.album, &name)), rows);
    }

    pub fn add_as_tall_as(&mut self, view: El, height: f32) {
        self.add(view, self.paper.rows_to_cover(height));
    }

    pub fn add_over_what_came_before(&mut self, view: El) {
        self.blocks.push(view);
    }

    pub fn on_striped_paper(self, first_stripe: Row, tall_at_least: f32) -> El {
        let rows = self.rows.max(self.paper.rows_to_cover(tall_at_least));
        el().w_full()
            .h(self.paper.tall(rows))
            .child(self.paper.stripes_and_holes(rows, first_stripe))
            .child(col().absolute(0.0, 0.0).w_full().children(self.blocks))
    }
}
