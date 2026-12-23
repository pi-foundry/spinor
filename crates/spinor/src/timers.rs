//! Sleeping spins, ordered by deadline (a min-heap).

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::time::Instant;

pub(crate) struct Timers<T: Ord> {
    heap: BinaryHeap<Reverse<(Instant, u64, T)>>,
    seq: u64,
}

impl<T: Ord> Timers<T> {
    pub(crate) fn new() -> Self {
        Timers {
            heap: BinaryHeap::new(),
            seq: 0,
        }
    }

    /// Add a timer. Timers with the same deadline fire in the order added.
    pub(crate) fn add(&mut self, deadline: Instant, item: T) {
        self.seq += 1;
        self.heap.push(Reverse((deadline, self.seq, item)));
    }

    pub(crate) fn next_deadline(&self) -> Option<Instant> {
        self.heap.peek().map(|Reverse((deadline, _, _))| *deadline)
    }

    /// Remove and return every item whose deadline is at or before `now`.
    pub(crate) fn pop_due(&mut self, now: Instant) -> Vec<T> {
        let mut due = Vec::new();
        while self.next_deadline().is_some_and(|d| d <= now) {
            if let Some(Reverse((_, _, item))) = self.heap.pop() {
                due.push(item);
            }
        }
        due
    }

    /// Every timer as (deadline, item), earliest first.
    #[cfg(feature = "pause")]
    pub(crate) fn entries(&self) -> Vec<(Instant, T)>
    where
        T: Copy,
    {
        let mut all: Vec<(Instant, u64, T)> = self.heap.iter().map(|r| r.0).collect();
        all.sort_by_key(|(d, seq, _)| (*d, *seq));
        all.into_iter().map(|(d, _, t)| (d, t)).collect()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn pops_only_due_items_in_deadline_order() {
        let t0 = Instant::now();
        let mut timers = Timers::new();
        timers.add(t0 + Duration::from_millis(30), 3);
        timers.add(t0 + Duration::from_millis(10), 1);
        timers.add(t0 + Duration::from_millis(20), 2);
        assert_eq!(timers.next_deadline(), Some(t0 + Duration::from_millis(10)));
        assert_eq!(timers.pop_due(t0 + Duration::from_millis(20)), vec![1, 2]);
        assert_eq!(
            timers.pop_due(t0 + Duration::from_millis(25)),
            Vec::<i32>::new()
        );
        assert_eq!(timers.pop_due(t0 + Duration::from_millis(30)), vec![3]);
        assert!(timers.is_empty());
    }

    #[test]
    fn equal_deadlines_keep_insertion_order() {
        let t0 = Instant::now();
        let mut timers = Timers::new();
        timers.add(t0, 5);
        timers.add(t0, 1);
        assert_eq!(timers.pop_due(t0), vec![5, 1]);
    }
}
