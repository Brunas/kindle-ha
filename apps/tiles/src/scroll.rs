//! Pages that change by themselves: back to the first page after a while without a touch (`home_after_seconds`), and
//! automatic scrolling from page to page (`auto_scroll_seconds`).
//!
//! A touch pauses the scrolling. It resumes after `home_after_seconds` without a touch, from the first page (or, when
//! that is 0, after one scroll interval, from the page shown). At night the panel rests on the first page (or, when
//! that is 0, on the page shown).

use std::time::{Duration, Instant};

const DEFAULT_HOME_AFTER: u64 = 60;
/// A page change is a full flash during which touches wait: faster than this, the panel is hard to use.
const MIN_SCROLL: u64 = 5;

pub struct Scroll {
    home_after: Duration,
    every: Option<Duration>,
    pages: usize,
    /// When the current page came up.
    shown_at: Instant,
    last_touch: Instant,
    /// Touched since the last automatic page change.
    browsing: bool,
}

impl Scroll {
    pub fn new(home_after: Option<u64>, every: Option<u64>, pages: usize, now: Instant) -> Scroll {
        Scroll {
            home_after: Duration::from_secs(home_after.unwrap_or(DEFAULT_HOME_AFTER)),
            every: every.filter(|s| *s > 0).map(|s| Duration::from_secs(s.max(MIN_SCROLL))),
            pages,
            shown_at: now,
            last_touch: now,
            browsing: false,
        }
    }

    pub fn touched(&mut self, now: Instant) {
        self.last_touch = now;
        self.browsing = true;
    }

    /// The user changed page.
    pub fn turned(&mut self, now: Instant) {
        self.shown_at = now;
    }

    /// The page changed by itself.
    pub fn scrolled(&mut self, now: Instant) {
        self.shown_at = now;
        self.browsing = false;
    }

    /// The next automatic page change from `page`, if there is one: (page to show, time left).
    pub fn next(&self, page: usize, now: Instant, night: bool) -> Option<(usize, Duration)> {
        if self.pages < 2 {
            return None;
        }
        let idle = now.duration_since(self.last_touch);
        let goes_home = self.browsing || night || self.every.is_none();
        if page != 0 && !self.home_after.is_zero() && goes_home {
            return Some((0, self.home_after.saturating_sub(idle)));
        }
        let every = self.every.filter(|_| !night)?;
        let pause = match self.browsing {
            true if self.home_after.is_zero() => every.saturating_sub(idle),
            true => self.home_after.saturating_sub(idle),
            false => Duration::ZERO,
        };
        let left = every.saturating_sub(now.duration_since(self.shown_at)).max(pause);
        Some(((page + 1) % self.pages, left))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn scrolls_through_every_page_and_wraps() {
        let t = Instant::now();
        let mut a = Scroll::new(Some(60), Some(30), 3, t);
        assert_eq!(a.next(0, t, false), Some((1, s(30))));
        assert_eq!(a.next(0, t + s(30), false), Some((1, s(0))));
        a.scrolled(t + s(30));
        // Long after the last touch, page 2 stays for its whole turn: no early return to the first page
        assert_eq!(a.next(1, t + s(30), false), Some((2, s(30))));
        a.scrolled(t + s(200));
        assert_eq!(a.next(2, t + s(210), false), Some((0, s(20))));
    }

    #[test]
    fn a_touch_pauses_then_goes_home_then_scrolls_again() {
        let t = Instant::now();
        let mut a = Scroll::new(Some(60), Some(10), 3, t);
        a.touched(t + s(5));
        // First page: it stays while in use
        assert_eq!(a.next(0, t + s(5), false), Some((1, s(60))));
        a.turned(t + s(5));
        assert_eq!(a.next(2, t + s(15), false), Some((0, s(50))));
        a.scrolled(t + s(65));
        assert_eq!(a.next(0, t + s(65), false), Some((1, s(10))));
    }

    #[test]
    fn without_a_return_home_scrolling_resumes_from_the_page_shown() {
        let t = Instant::now();
        let mut a = Scroll::new(Some(0), Some(20), 3, t);
        a.touched(t + s(15));
        assert_eq!(a.next(1, t + s(15), false), Some((2, s(20))));
    }

    #[test]
    fn rests_on_the_first_page_at_night() {
        let t = Instant::now();
        let mut a = Scroll::new(Some(60), Some(30), 3, t);
        a.scrolled(t + s(100));
        assert_eq!(a.next(2, t + s(101), true), Some((0, s(0))));
        assert_eq!(a.next(0, t + s(101), true), None);
        // Morning
        assert_eq!(a.next(0, t + s(9_000), false), Some((1, s(0))));
    }

    #[test]
    fn off_by_default() {
        let t = Instant::now();
        for every in [None, Some(0)] {
            let mut a = Scroll::new(None, every, 3, t);
            assert_eq!(a.next(0, t + s(999), false), None);
            a.touched(t);
            assert_eq!(a.next(1, t + s(10), false), Some((0, s(50))));
            assert_eq!(Scroll::new(Some(0), every, 3, t).next(1, t + s(999), false), None);
        }
        // One page: nowhere to go
        assert_eq!(Scroll::new(None, Some(30), 1, t).next(0, t + s(999), false), None);
        // Too fast to use: raised to the minimum
        assert_eq!(Scroll::new(None, Some(1), 2, t).next(0, t, false), Some((1, s(MIN_SCROLL))));
    }
}
