//! Office submenus. A band ends on the last inclusive logical row.
//! Only split between controls or inside flat portions of a panel.
use super::{Bands, DisplayFrame, Seams, TITLE, WIDTH};

pub(super) const STADIUM: Seams = &[(0, 18), (148, 23), (152, 38), (288, 54), (320, 72)];
const EXIT: Seams = &[(0, 18), (264, 54), (320, 72)];
const TEAM: Seams = &[(0, 18), (4, 36), (238, 54), (320, 72)];
const SQUAD: Seams = &[
    (0, 18),
    (4, 21),
    (89, 30),
    (141, 37),
    (178, 43),
    (216, 47),
    (238, 54),
    (320, 72),
];
const CONTRACTS: Seams = &[
    (0, 18),
    (4, 21),
    (74, 29),
    (101, 35),
    (150, 41),
    (198, 47),
    (238, 54),
    (320, 72),
];
// Keep the original file highlights intact. The four-pixel gutter between
// the two columns is deliberately inactive, including on the last page.
const FILE_ROWS: Seams = &[(0, 18), (8, 27), (128, 45), (246, 54), (320, 72)];
const ARCHIVE_FOOT: Seams = &[(0, 36), (264, 54), (320, 72)];
const MARKET: Seams = &[(0, 18), (2, 27), (155, 36), (163, 45), (315, 54), (320, 72)];
const ROSTER: Seams = &[
    (0, 18),
    (2, 20),
    (77, 27),
    (129, 33),
    (155, 36),
    (163, 45),
    (315, 54),
    (320, 72),
];
const OFFERS: Seams = &[
    (0, 18),
    (2, 27),
    (155, 36),
    (162, 38),
    (228, 45),
    (270, 50),
    (315, 54),
    (320, 72),
];
const PLAYERS: Seams = &[
    (0, 18),
    (2, 20),
    (77, 27),
    (129, 33),
    (155, 36),
    (162, 38),
    (228, 45),
    (270, 50),
    (315, 54),
    (320, 72),
];
const RANK: Seams = &[
    (0, 18),
    (7, 21),
    (99, 30),
    (135, 33),
    (163, 37),
    (191, 40),
    (219, 44),
    (247, 47),
    (282, 51),
    (312, 54),
    (320, 72),
];
const RESULT: Seams = &[
    (0, 18),
    (2, 23),
    (132, 31),
    (144, 38),
    (283, 48),
    (314, 54),
    (320, 72),
];
const CUP: Seams = &[
    (0, 18),
    (9, 24),
    (119, 33),
    (167, 41),
    (258, 48),
    (310, 54),
    (320, 72),
];

// Only the interior of a continuous clickable row accepts a click
// in the added space. Keep the gaps between separate panels inactive.
const BUILD_ROWS: Seams = &[(0, 18), (8, 24), (102, 36), (181, 48), (288, 54), (320, 72)];
const RATES: Seams = &[
    (0, 12),
    (149, 28),
    (153, 34),
    (201, 48),
    (257, 54),
    (265, 60),
    (320, 72),
];
const CREDIT_INFO: Seams = &[
    (0, 12),
    (149, 28),
    (153, 41),
    (257, 54),
    (265, 60),
    (320, 72),
];
const PROMPT: Seams = &[(0, 12), (265, 60), (320, 72)];

pub(super) fn active_gap(seams: Seams, x: usize) -> bool {
    if x == 0 || x >= 319 {
        return false;
    }
    (seams == BUILD_ROWS && matches!(x, 8 | 102 | 181 | 288))
        || (seams == RATES && matches!(x, 201 | 257))
        || ([TEAM, SQUAD, CONTRACTS].contains(&seams) && x < 240)
        || [MARKET, PLAYERS, ROSTER, OFFERS, RESULT, CUP, RANK].contains(&seams)
}

pub(super) fn detect(frame: &DisplayFrame, exit: bool) -> Option<Bands> {
    let at = |x: usize, y: usize| frame.art[y * WIDTH + x];
    let size = |x, y| {
        let a = at(x, y);
        (a.width, a.height)
    };
    let clear = |x, top, end| (top..end).all(|y| at(x, y).ink.id == 0);
    if at(15, 15).sheet == 46 && at(310, 220).sheet == 46 {
        // Keep the six sponsor slots and the jersey at their native aspect.
        return Some(&[
            (14, &[(0, 18), (8, 36), (312, 54), (320, 72)]),
            (
                54,
                &[
                    (0, 18),
                    (3, 21),
                    (53, 27),
                    (105, 33),
                    (157, 39),
                    (209, 45),
                    (261, 51),
                    (317, 54),
                    (320, 72),
                ],
            ),
            (
                110,
                &[(0, 18), (2, 27), (119, 36), (173, 45), (314, 54), (320, 72)],
            ),
            (239, &[(0, 18), (2, 27), (119, 41), (312, 54), (320, 72)]),
        ]);
    }
    if at(22, 28).sheet == 47 && at(295, 28).sheet == 47 {
        // Preserve the animated labels and printer in one continuous field.
        return Some(&[
            (25, super::CENTER),
            (229, &[(0, 18), (31, 36), (289, 54), (320, 72)]),
        ]);
    }
    // The title belongs to the entire screen, the file browser and
    // statement share their footer with the return button.
    if size(8, 35) == (242, 182) && at(8, 35).sheet == 4 {
        return Some(&[
            (32, super::CENTER),
            (162, FILE_ROWS),
            (239, &[(0, 18), (8, 36), (245, 54), (320, 72)]),
        ]);
    }
    if size(10, 10) == (311, 187) && size(10, 200) == (259, 42) {
        return Some(&[
            (192, TITLE),
            (239, &[(0, 18), (7, 36), (262, 54), (320, 72)]),
        ]);
    }
    // Season summaries have a manager header beside the ranking,
    // a separate event list below it and no exit button.
    if !exit && size(30, 40) == (223, 61) && size(20, 145) == (296, 83) {
        return Some(&[
            (109, &[(0, 18), (26, 36), (242, 54), (320, 72)]),
            (239, &[(0, 18), (13, 36), (302, 54), (320, 72)]),
        ]);
    }
    if !exit && size(15, 15) == (239, 182) && at(262, 100).sheet == 22 {
        return Some(&[(239, TEAM)]);
    }
    if !exit {
        return None;
    }
    if at(10, 100).sheet == 49 && at(310, 100).sheet == 49 {
        return Some(&[
            (182, &[(26, 22), (201, 48), (295, 72)]),
            (239, &[(26, 22), (201, 48), (264, 72)]),
        ]);
    }
    if at(5, 8).sheet == 50 && at(75, 33).sheet == 50 {
        return Some(&[(239, &[(0, 36), (320, 72)])]);
    }
    if size(15, 15) == (239, 182) && at(262, 100).sheet == 22 {
        // The three formation buttons sit below the squad. Move all of
        // the obscured status cells together with the tactics board.
        if matches!(at(5, 194).sheet, 24 | 25)
            && matches!(at(65, 194).sheet, 24 | 25)
            && [89, 141].iter().all(|&x| clear(x, 19, 174))
        {
            return Some(&[
                (18, TEAM),
                (173, &[(0, 18), (4, 21), (89, 31), (141, 54), (320, 72)]),
                (191, &[(0, 18), (4, 54), (320, 72)]),
                (239, &[(0, 18), (58, 30), (118, 42), (177, 54), (320, 72)]),
            ]);
        }
        if [89, 141, 178, 216].iter().all(|&x| clear(x, 19, 174)) {
            return Some(&[(18, TEAM), (173, SQUAD), (239, TEAM)]);
        }
        if [74, 101, 150, 198].iter().all(|&x| clear(x, 19, 174)) {
            return Some(&[(18, TEAM), (173, CONTRACTS), (239, TEAM)]);
        }
        return Some(&[(239, TEAM)]);
    }
    if size(15, 15) == (158, 182) && size(180, 20) == (156, 113) {
        // Do not let a long name or price in one list shift the opposite
        // list. Retain the same panel edges in all four combinations.
        let roster = [77, 129].iter().all(|&x| clear(x, 25, 182));
        let offers = [228, 270].iter().all(|&x| clear(x, 25, 107));
        const BOTTOM: Seams = &[(0, 18), (4, 27), (153, 36), (264, 54), (320, 72)];
        const fn rows(top: Seams, lower: Seams) -> [(usize, Seams); 5] {
            [
                (24, MARKET),
                (106, top),
                (181, lower),
                (182, MARKET),
                (239, BOTTOM),
            ]
        }
        const BOTH: Bands = &rows(PLAYERS, ROSTER);
        const LEFT: Bands = &rows(ROSTER, ROSTER);
        const RIGHT: Bands = &rows(OFFERS, MARKET);
        const PLAIN: Bands = &rows(MARKET, MARKET);
        return Some(match (roster, offers) {
            (true, true) => BOTH,
            (true, false) => LEFT,
            (false, true) => RIGHT,
            (false, false) => PLAIN,
        });
    }
    if size(15, 15) == (294, 180) {
        return Some(&[
            (189, &[(0, 18), (15, 36), (302, 54), (320, 72)]),
            (239, &[(0, 18), (264, 54), (320, 72)]),
        ]);
    }
    if size(15, 15) == (294, 169) {
        return Some(&[
            (
                96,
                &[
                    (0, 18),
                    (15, 27),
                    (176, 36),
                    (234, 45),
                    (304, 54),
                    (320, 72),
                ],
            ),
            (184, &[(0, 18), (15, 27), (176, 45), (304, 54), (320, 72)]),
            (239, &[(0, 18), (264, 54), (320, 72)]),
        ]);
    }
    if size(10, 10) == (136, 223) && size(150, 10) == (169, 181) {
        return Some(&[
            (
                191,
                &[(0, 18), (7, 26), (139, 34), (147, 44), (312, 54), (320, 72)],
            ),
            (239, &[(0, 18), (7, 26), (139, 34), (264, 54), (320, 72)]),
        ]);
    }
    if size(10, 10) == (309, 144) {
        return Some(&[
            (155, TITLE),
            (239, &[(0, 18), (7, 36), (260, 54), (320, 72)]),
        ]);
    }
    if size(10, 10) == (225, 187) && size(240, 10) == (83, 187) {
        return Some(&[
            (192, &[(0, 18), (7, 30), (228, 42), (232, 54), (320, 72)]),
            (239, &[(0, 18), (7, 36), (262, 54), (320, 72)]),
        ]);
    }
    if size(155, 19) == (140, 83) && size(12, 110) == (284, 83) {
        return Some(&[(102, STADIUM), (189, BUILD_ROWS), (239, EXIT)]);
    }
    if size(155, 19) == (110, 83) && at(26, 35).sheet == 42 {
        // A single prompt and its numeric input share the whole bottom line.
        return Some(&[(101, RATES), (189, CREDIT_INFO), (239, PROMPT)]);
    }
    if size(70, 20) == (188, 179) {
        return Some(&[(239, &[(0, 18), (63, 36), (247, 54), (320, 72)])]);
    }
    if size(50, 15) == (251, 182) {
        return Some(&[
            (191, &[(0, 18), (37, 36), (284, 54), (320, 72)]),
            (239, EXIT),
        ]);
    }
    if size(10, 10) == (315, 174) {
        return Some(&[
            (175, super::PANEL),
            (177, &[(0, 18), (5, 54), (320, 72)]),
            (239, ARCHIVE_FOOT),
        ]);
    }
    if size(10, 10) == (315, 186)
        && at(5, 200).sheet == 24
        && [132, 144, 283].iter().all(|&x| clear(x, 16, 187))
    {
        return Some(&[
            (15, super::PANEL),
            (187, RESULT),
            (189, super::PANEL),
            (239, EXIT),
        ]);
    }
    if size(10, 10) == (309, 181)
        && size(35, 180) == (309, 181)
        && [99, 135, 163, 191, 219, 247, 282]
            .iter()
            .all(|&x| clear(x, 18, 187))
    {
        return Some(&[(17, TITLE), (186, RANK), (190, TITLE), (239, EXIT)]);
    }
    // European league phase, including page two. Its goals and points
    // columns differ from the domestic table and the country ranking.
    if size(10, 10) == (309, 181) && size(35, 180) == (309, 181) {
        return Some(&[
            (17, TITLE),
            (186, &[(0, 18), (154, 36), (310, 54), (320, 72)]),
            (190, TITLE),
            (239, EXIT),
        ]);
    }
    if matches!(size(10, 100), (309, 100..=180)) && at(5, 200).sheet == 24 {
        let start = 100usize.saturating_sub(at(10, 100).y as usize);
        let body = if [119, 167, 258].iter().all(|&x| clear(x, start + 11, 190)) {
            CUP
        } else {
            TITLE
        };
        return match (start, body == CUP) {
            (23, true) => Some(&[(33, TITLE), (189, CUP), (239, EXIT)]),
            (27, true) => Some(&[(37, TITLE), (189, CUP), (239, EXIT)]),
            _ => Some(&[(189, TITLE), (239, EXIT)]),
        };
    }
    None
}

#[test]
fn continuous_rows_and_credit_input() {
    use super::{Layout, Wide, forward};
    for (row, y, cols) in [(RATES, 37, 161..259), (BUILD_ROWS, 124, 7..289)] {
        let mut wide = Wide::default();
        wide.layout = Layout::Page(if row == RATES {
            &[(239, RATES)]
        } else {
            &[(239, BUILD_ROWS)]
        });
        for px in forward(cols.start, row)..forward(cols.end, row) {
            let (x, _, gap) = wide.mouse(px as i32, y * 3);
            assert!(!gap && cols.contains(&(x as usize)), "inactive at {px}");
        }
    }
    assert!(!active_gap(RATES, 149));
    assert!(!active_gap(RATES, 265));
    for x in 1..264 {
        assert_eq!(forward(x, PROMPT) - forward(0, PROMPT), 3 * x);
    }
}

#[test]
fn file_columns_archive_buttons_and_market_rows() {
    use super::{forward, inverse};
    for seams in [FILE_ROWS, ARCHIVE_FOOT, MARKET, PLAYERS, ROSTER, OFFERS] {
        for x in 0..WIDTH {
            for dx in 0..3 {
                assert_eq!(inverse(forward(x, seams) + dx, seams), (x, false));
            }
        }
    }
    for start in [10, 130] {
        assert_eq!(
            forward(start + 115, FILE_ROWS) - forward(start, FILE_ROWS),
            345
        );
    }
    assert!(!active_gap(FILE_ROWS, 128));
    for seams in [PLAYERS, ROSTER, OFFERS] {
        for edge in [0, 157, 161, 316] {
            assert_eq!(forward(edge, seams), forward(edge, MARKET));
        }
    }
}
