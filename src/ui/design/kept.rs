use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

pub struct Kept<From, Made>(RefCell<LastUsed<From, Rc<Made>>>);

impl<From, Made> Default for Kept<From, Made> {
    fn default() -> Self {
        Kept(RefCell::new(LastUsed::at_most(1)))
    }
}

impl<From: Clone + PartialEq, Made> Kept<From, Made> {
    pub fn get(&self, from: &From, make: impl FnOnce(&From) -> Made) -> Rc<Made> {
        self.0.borrow_mut().get(from, |from| Rc::new(make(from)))
    }

    pub fn all(&self, is_so: impl Fn(&Made) -> bool) -> bool {
        self.0.borrow().kept.iter().all(|(_, made)| is_so(made))
    }
}

pub struct LastUsed<From, Made> {
    most: usize,
    kept: VecDeque<(From, Made)>,
}

impl<From, Made> LastUsed<From, Made> {
    pub const fn at_most(most: usize) -> Self {
        LastUsed { most, kept: VecDeque::new() }
    }
}

impl<From: Clone + PartialEq, Made: Clone> LastUsed<From, Made> {
    pub fn get(&mut self, from: &From, make: impl FnOnce(&From) -> Made) -> Made {
        let place = self.kept.iter().position(|(before, _)| before == from);
        let used = place.and_then(|place| self.kept.remove(place)).unwrap_or_else(|| (from.clone(), make(from)));
        let made = used.1.clone();
        self.kept.push_back(used);
        if self.kept.len() > self.most {
            self.kept.pop_front();
        }
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_used_last_is_made_once_and_the_rest_is_let_go() {
        let mut kept = LastUsed::at_most(2);
        let mut made = Vec::new();
        for number in [1, 2, 1, 3, 1, 2] {
            let answer = kept.get(&number, |number| {
                made.push(*number);
                10 * number
            });
            assert_eq!(answer, 10 * number);
        }
        assert_eq!(made, [1, 2, 3, 2]);
    }
}
