use std::cell::RefCell;
use std::rc::Rc;

pub struct Kept<From, Made>(RefCell<Option<(From, Rc<Made>)>>);

impl<From, Made> Default for Kept<From, Made> {
    fn default() -> Self {
        Kept(RefCell::new(None))
    }
}

impl<From: Clone + PartialEq, Made> Kept<From, Made> {
    pub fn get(&self, from: &From, make: impl FnOnce(&From) -> Made) -> Rc<Made> {
        let mut kept = self.0.borrow_mut();
        match &*kept {
            Some((before, made)) if before == from => made.clone(),
            _ => kept.insert((from.clone(), Rc::new(make(from)))).1.clone(),
        }
    }
}
