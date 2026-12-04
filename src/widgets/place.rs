//! Where a desktop widget stands: a free place for a new one, and the places a dragged one is drawn to. Screen
//! pixels throughout; the canvas's distances (page «Виджеты · Windows») are at 100% and come in with the scale.

/// Between two widgets, from the screen's edge, and how near a dragged widget must come to a place to be drawn to
/// it, at 100%
pub const GAP: f32 = 8.0;
pub const EDGE: f32 = 16.0;
const NEAR: f32 = 10.0;
/// A small widget's side: new widgets are tried at every place a small one and its gap wide
const STEP: f32 = 168.0 + GAP;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn middle(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    /// The two have a pixel in common
    pub fn meets(&self, other: &Rect) -> bool {
        self.x < other.right() && other.x < self.right() && self.y < other.bottom() && other.y < self.bottom()
    }

    fn grown(&self, by: i32) -> Rect {
        Rect { x: self.x - by, y: self.y - by, w: self.w + 2 * by, h: self.h + 2 * by }
    }
}

/// Where a dragged widget is put: where it was dragged to, or, when that is near enough, 16 px from an edge of the
/// screen's work area, 8 px beside another widget, or in line with one it stands over or under. Its left top.
pub fn snap(moving: Rect, others: &[Rect], work: Rect, scale: f32) -> (i32, i32) {
    let px = |v: f32| (v * scale).round() as i32;
    let (gap, edge, near) = (px(GAP), px(EDGE), px(NEAR));
    // The nearest of the places that are near enough
    let drawn = |at: i32, places: &[i32]| {
        places.iter().copied().filter(|p| (p - at).abs() <= near).min_by_key(|p| (p - at).abs()).unwrap_or(at)
    };
    // Along one line of the two (left to right, or top to bottom): where the widget is on it and how long, its
    // stretch on the other line, the work area's two ends, and every other widget as its start and end on this line
    // and on the other. Beside another widget when the two share some of the other line; in line with it when one is
    // over the other there, or nearly.
    let along = |at: i32, size: i32, mine: (i32, i32), (from, to): (i32, i32), theirs: &[(i32, i32, i32, i32)]| {
        let mut places = vec![from + edge, to - edge - size];
        for &(start, end, across_start, across_end) in theirs {
            // The room between the two on the other line: below zero when they share some of it
            let apart = (mine.0 - across_end).max(across_start - mine.1);
            if apart < -near {
                places.extend([end + gap, start - gap - size]);
            } else if apart <= gap + near {
                places.extend([start, end - size]);
            }
        }
        drawn(at, &places)
    };
    let columns: Vec<_> = others.iter().map(|o| (o.x, o.right(), o.y, o.bottom())).collect();
    let rows: Vec<_> = others.iter().map(|o| (o.y, o.bottom(), o.x, o.right())).collect();
    let x = along(moving.x, moving.w, (moving.y, moving.bottom()), (work.x, work.right()), &columns);
    let y = along(moving.y, moving.h, (x, x + moving.w), (work.y, work.bottom()), &rows);
    (x, y)
}

/// A place for a new widget: the free one nearest to the work area's right top, of those a small widget and its gap
/// apart, where it meets none of what stands there already (the app's widgets, and other apps' windows that live
/// on the desktop) and keeps its gap to them. So the app's own widgets fill the right edge from the top down (of
/// two places as near, the one further down), and a new one stands beside another app's column rather than far
/// below it. Nothing free: the right top.
pub fn free_place((w, h): (i32, i32), taken: &[Rect], work: Rect, scale: f32) -> (i32, i32) {
    let px = |v: f32| (v * scale).round() as i32;
    let (gap, edge, step) = (px(GAP), px(EDGE), px(STEP).max(1));
    let first = (work.right() - edge - w, work.y + edge);
    // How far from the right top (left and down together), then how far left
    let mut nearest: Option<((i32, i32), (i32, i32))> = None;
    let mut x = first.0;
    while x >= work.x + edge {
        let mut y = first.1;
        while y + h <= work.bottom() - edge {
            let here = Rect { x, y, w, h };
            let far = ((first.0 - x) + (y - first.1), first.0 - x);
            if nearest.is_none_or(|n| far < n.0) && !taken.iter().any(|t| t.meets(&here.grown(gap))) {
                nearest = Some((far, (x, y)));
            }
            y += step;
        }
        x -= step;
    }
    nearest.map(|n| n.1).unwrap_or(first)
}

/// A widget that grew (another size) or whose screen shrank, moved back inside a work area as far as it has to.
pub fn kept_inside(rect: Rect, work: Rect) -> (i32, i32) {
    let x = rect.x.min(work.right() - rect.w).max(work.x);
    let y = rect.y.min(work.bottom() - rect.h).max(work.y);
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect { x: 0, y: 0, w: 1920, h: 1032 };

    fn small(x: i32, y: i32) -> Rect {
        Rect { x, y, w: 168, h: 168 }
    }

    fn medium(x: i32, y: i32) -> Rect {
        Rect { x, y, w: 344, h: 168 }
    }

    #[test]
    fn a_dragged_widget_is_drawn_to_the_screens_edges() {
        // 16 px from the right and the top, when within 10 px of that
        assert_eq!(snap(small(1730, 22), &[], WORK, 1.0), (1736, 16));
        assert_eq!(snap(small(1700, 60), &[], WORK, 1.0), (1700, 60), "too far: it stays where it was dropped");
        assert_eq!(snap(small(10, 850), &[], WORK, 1.0), (16, 848), "the left and the bottom too");
        // At 150% the distances are 24 px and 15 px
        let work = Rect { x: 0, y: 0, w: 2880, h: 1548 };
        assert_eq!(snap(Rect { x: 2590, y: 30, w: 252, h: 252 }, &[], work, 1.5), (2604, 24));
    }

    #[test]
    fn a_dragged_widget_is_drawn_beside_another_and_in_line_with_it() {
        let other = medium(1560, 16);
        // Under it: 8 px below, its left in line with the other's
        assert_eq!(snap(small(1565, 190), &[other], WORK, 1.0), (1560, 192));
        // Under it at its right end: the right edges in line
        assert_eq!(snap(small(1730, 195), &[other], WORK, 1.0), (1736, 192));
        // Left of it: 8 px beside, the tops in line
        assert_eq!(snap(small(1380, 20), &[other], WORK, 1.0), (1384, 16));
        // Far from it: nothing draws it
        assert_eq!(snap(small(900, 500), &[other], WORK, 1.0), (900, 500));
    }

    #[test]
    fn two_small_widgets_stand_under_a_medium_one() {
        let medium = medium(1560, 16);
        let first = snap(small(1556, 196), &[medium], WORK, 1.0);
        assert_eq!(first, (1560, 192));
        let second = snap(small(1740, 188), &[medium, small(first.0, first.1)], WORK, 1.0);
        assert_eq!(second, (1736, 192), "8 px beside the first, its right edge under the medium one's");
    }

    #[test]
    fn a_new_widget_takes_the_first_free_place_from_the_right_top() {
        assert_eq!(free_place((344, 168), &[], WORK, 1.0), (1560, 16));
        // Under the one that stands there, then under that
        let one = medium(1560, 16);
        assert_eq!(free_place((168, 168), &[one], WORK, 1.0), (1736, 192));
        let two = small(1736, 192);
        assert_eq!(free_place((344, 344), &[one, two], WORK, 1.0), (1560, 368));
        // Another app's window fills the right edge: the next column
        let column = Rect { x: 1500, y: 0, w: 420, h: 1032 };
        let (x, y) = free_place((168, 168), &[column], WORK, 1.0);
        assert!(x + 168 + 8 <= 1500 && y == 16, "left of it: {x}, {y}");
        // Another app's column that leaves room far below it: beside it at the top, not under it
        let tall = Rect { x: 1500, y: 40, w: 400, h: 700 };
        assert_eq!(free_place((344, 168), &[tall], WORK, 1.0), (1032, 16));
        // No room anywhere: the right top all the same
        let all = Rect { x: 0, y: 0, w: 1920, h: 1032 };
        assert_eq!(free_place((344, 344), &[all], WORK, 1.0), (1560, 16));
    }

    #[test]
    fn a_widget_that_grew_past_the_screen_is_moved_back_inside() {
        assert_eq!(kept_inside(Rect { x: 1736, y: 800, w: 344, h: 344 }, WORK), (1576, 688));
        assert_eq!(kept_inside(small(500, 300), WORK), (500, 300), "inside already: where it was");
    }
}
