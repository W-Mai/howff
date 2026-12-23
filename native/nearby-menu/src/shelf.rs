use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Presentation {
    #[default]
    Grid,
    Rack,
}

pub const RACK_SIDES: usize = 3;

// One spare spine per side keeps the exposed edge populated during a turn.
pub fn rack_window(selected: usize, count: usize) -> (usize, usize, usize) {
    let visible = count.min(2 * (RACK_SIDES + 1) + 1);
    let cursor = visible.saturating_sub(1) / 2;
    ((selected + count - cursor) % count.max(1), cursor, visible)
}

pub fn rack_navigate(selected: usize, count: usize, action: &str) -> usize {
    if count < 2 {
        return 0;
    }
    match action {
        "left" => (selected + count - 1) % count,
        "right" => (selected + 1) % count,
        "page_up" | "up" => selected.saturating_sub(RACK_SIDES),
        "page_down" | "down" => (selected + RACK_SIDES).min(count - 1),
        _ => selected,
    }
}

pub const MAX_WINDOW_ITEMS: usize = 128;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Grid {
    pub columns: usize,
    pub rows: usize,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            columns: 3,
            rows: 1,
        }
    }
}

impl Grid {
    pub fn valid(self) -> bool {
        self.columns > 0
            && self.rows > 0
            && self
                .columns
                .checked_mul(self.rows)
                .is_some_and(|capacity| capacity <= MAX_WINDOW_ITEMS)
    }

    pub fn capacity(self) -> usize {
        self.columns * self.rows
    }

    pub fn first(self, selected: usize) -> usize {
        selected / self.capacity() * self.capacity()
    }

    pub fn navigate(self, selected: usize, count: usize, action: &str) -> usize {
        if count == 0 {
            return 0;
        }
        let selected = selected.min(count - 1);
        let first = self.first(selected);
        let local = selected - first;
        let row = local / self.columns;
        let column = local % self.columns;
        let next = match action {
            "up" if row > 0 => Some(selected - self.columns),
            "up" if first > 0 => Some(first - self.columns + column),
            "down" if row + 1 < self.rows && selected + self.columns < count => {
                Some(selected + self.columns)
            }
            "down" if first + self.capacity() < count => Some(first + self.capacity() + column),
            "down" if row + 1 < self.rows => Some(count - 1),
            // Horizontal input follows reading order. The grid only decides
            // when the new selection crosses a page boundary.
            "left" => Some(selected.saturating_sub(1)),
            "right" => Some(selected + 1),
            "page_up" if first > 0 => Some(selected - self.capacity()),
            "page_down" if first + self.capacity() < count => Some(selected + self.capacity()),
            _ => None,
        };
        next.unwrap_or(selected).min(count - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, VecDeque};

    #[test]
    fn rack_windows_are_bounded_unique_and_keep_the_selected_key() {
        assert_eq!(rack_window(0, 0), (0, 0, 0));
        for count in (1..32).chain([4097]) {
            let mut selected = 0;
            for expected in 0..count {
                let (first, cursor, len) = rack_window(selected, count);
                let slots: Vec<_> = (first..first + len).map(|i| i % count).collect();
                assert_eq!(slots[cursor], expected);
                assert!(len <= 2 * RACK_SIDES + 3);
                assert_eq!(slots.iter().collect::<BTreeSet<_>>().len(), len);
                let next = rack_navigate(selected, count, "right");
                assert_eq!(rack_navigate(next, count, "left"), selected);
                selected = next;
            }
            assert_eq!(selected, 0);
            assert_eq!(rack_navigate(count - 1, count, "page_down"), count - 1);
        }
    }

    #[test]
    fn bounded_grids_reach_every_entry_and_preserve_reading_order() {
        for columns in 1..=4 {
            for rows in 1..=7 {
                let grid = Grid { columns, rows };
                assert!(grid.valid());
                for count in 1..=35 {
                    for index in 0..count {
                        assert_eq!(
                            grid.navigate(index, count, "right"),
                            (index + 1).min(count - 1)
                        );
                        assert_eq!(grid.navigate(index, count, "left"), index.saturating_sub(1));
                    }
                    let mut seen = BTreeSet::from([0]);
                    let mut queue = VecDeque::from([0]);
                    while let Some(selected) = queue.pop_front() {
                        for action in ["up", "down", "left", "right", "page_up", "page_down"] {
                            let next = grid.navigate(selected, count, action);
                            assert!(next < count);
                            assert!(next - grid.first(next) < grid.capacity());
                            if seen.insert(next) {
                                queue.push_back(next);
                            }
                        }
                    }
                    assert_eq!(seen.len(), count);
                }
            }
        }
        assert!(
            !Grid {
                columns: 0,
                rows: 1
            }
            .valid()
        );
        assert!(
            !Grid {
                columns: usize::MAX,
                rows: 2
            }
            .valid()
        );
        assert!(
            !Grid {
                columns: 3,
                rows: MAX_WINDOW_ITEMS
            }
            .valid()
        );
        let grid = Grid {
            columns: 3,
            rows: 2,
        };
        assert_eq!(grid.navigate(1, 8, "page_down"), 7);
        assert_eq!(grid.navigate(7, 8, "page_up"), 1);
        assert_eq!(grid.navigate(4, 8, "up"), 1);
        assert_eq!(grid.navigate(3, 8, "down"), 6);
        assert_eq!(grid.navigate(6, 8, "up"), 3);
        assert_eq!(grid.navigate(4, 8, "down"), 7);
        assert_eq!(grid.navigate(6, 8, "down"), 7);
    }
}
