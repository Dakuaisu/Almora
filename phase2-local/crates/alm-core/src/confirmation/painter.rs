//! What the bill's picture and the purchase order's are drawn with: the HTML's 720 px paper on
//! the 760 px page `htmlToPNG` renders (L4718-4766), runs of text, and tables with collapsed 1px
//! borders and auto column widths. Every position comes from the caller's text measure.
use super::bill_image::{
    BILL_IMAGE_SCALE, BILL_IMAGE_WIDTH, BillImage, DrawOp, FontStyle, TextAlign,
};

pub(super) type Measure<'a> = &'a dyn Fn(&str, u32, FontStyle) -> f32;

/// Noto Sans: ascender 1.069 em, descender 0.293 em, no line gap (`line-height: normal`).
const ASCENT: f32 = 1.069;
const LINE: f32 = 1.362;
pub(super) const INK: u32 = 0x000000;
pub(super) const BLUE: u32 = 0x1d4ed8;
pub(super) const RULE: u32 = 0x2563eb;
const GRID: u32 = 0x8b97a8;
pub(super) const BAND: u32 = 0xeef2fb;

/// The paper is 720 px wide, centred, with a 1.5px border and 26px 30px of padding: where what
/// is on it starts and ends.
pub(super) const LEFT: f32 = 20.0 + 1.5 + 30.0;
pub(super) const RIGHT: f32 = 20.0 + 720.0 - 1.5 - 30.0;
pub(super) const CONTENT: f32 = RIGHT - LEFT;
pub(super) const TOP: f32 = 1.5 + 26.0;

pub(super) fn line_height(size: u32) -> f32 {
    f32::from(u16::try_from(size).unwrap_or(u16::MAX)) * LINE
}

pub(super) fn baseline(size: u32) -> f32 {
    f32::from(u16::try_from(size).unwrap_or(u16::MAX)) * ASCENT
}

#[allow(clippy::cast_possible_truncation)]
pub(super) fn px(value: f32) -> i32 {
    value.round() as i32
}

/// A run of text in one font: `(text, size, style, colour)`.
pub(super) type Run = (String, u32, FontStyle, u32);

pub(super) fn run(text: impl Into<String>, size: u32, style: FontStyle, color: u32) -> Run {
    (text.into(), size, style, color)
}

/// One table cell: its lines (each a list of runs), its alignment and the columns it takes.
pub(super) struct Cell {
    pub(super) lines: Vec<Vec<Run>>,
    align: TextAlign,
    span: usize,
}

impl Cell {
    pub(super) fn text(
        text: impl Into<String>,
        size: u32,
        style: FontStyle,
        align: TextAlign,
    ) -> Self {
        Self {
            lines: vec![vec![run(text, size, style, INK)]],
            align,
            span: 1,
        }
    }

    /// `colspan`.
    pub(super) fn over(self, span: usize) -> Self {
        Self { span, ..self }
    }
}

/// Each cell with the first of the columns it takes.
fn placed(cells: &[Cell]) -> impl Iterator<Item = (usize, &Cell)> {
    cells.iter().scan(0, |next, cell| {
        let column = *next;
        *next += cell.span;
        Some((column, cell))
    })
}

/// A table's columns across the paper (`width: 100%`).
pub(super) struct Columns {
    widths: Vec<f32>,
    edges: Vec<f32>,
}

pub(super) struct Painter<'a> {
    pub(super) ops: Vec<DrawOp>,
    pub(super) measure: Measure<'a>,
}

impl<'a> Painter<'a> {
    pub(super) fn new(measure: Measure<'a>) -> Self {
        Self {
            ops: Vec::new(),
            measure,
        }
    }

    pub(super) fn width(&self, runs: &[Run]) -> f32 {
        runs.iter()
            .map(|(text, size, style, _)| (self.measure)(text, *size, *style))
            .sum()
    }

    /// Draws `runs` on one baseline, starting at `x`.
    pub(super) fn runs(&mut self, x: f32, y: f32, runs: &[Run]) {
        let mut caret = x;
        for (text, size, style, color) in runs {
            if !text.is_empty() {
                self.ops.push(DrawOp::Text {
                    x: px(caret),
                    y: px(y),
                    size: *size,
                    style: *style,
                    align: TextAlign::Left,
                    color: *color,
                    text: text.clone(),
                });
            }
            caret += (self.measure)(text, *size, *style);
        }
    }

    /// Draws `runs` aligned within `[left, right]` (`text-align`).
    pub(super) fn aligned(
        &mut self,
        (left, right): (f32, f32),
        y: f32,
        align: TextAlign,
        runs: &[Run],
    ) {
        if let ([(text, size, style, color)], TextAlign::Center | TextAlign::Right) = (runs, align)
        {
            if !text.is_empty() {
                self.ops.push(DrawOp::Text {
                    x: px(if align == TextAlign::Right {
                        right
                    } else {
                        f32::midpoint(left, right)
                    }),
                    y: px(y),
                    size: *size,
                    style: *style,
                    align,
                    color: *color,
                    text: text.clone(),
                });
            }
            return;
        }
        let width = self.width(runs);
        let x = match align {
            TextAlign::Left => left,
            TextAlign::Center => left + (right - left - width) / 2.0,
            TextAlign::Right => right - width,
        };
        self.runs(x, y, runs);
    }

    pub(super) fn fill(&mut self, (x, y, w, h): (f32, f32, f32, f32), color: u32) {
        self.ops.push(DrawOp::FillRect {
            x: px(x),
            y: px(y),
            w: px(x + w) - px(x),
            h: px(y + h) - px(y),
            color,
        });
    }

    fn stroke(&mut self, (x, y, w, h): (f32, f32, f32, f32), color: u32, width_tenths: u32) {
        self.ops.push(DrawOp::StrokeRect {
            x: px(x),
            y: px(y),
            w: px(x + w) - px(x),
            h: px(y + h) - px(y),
            color,
            width: width_tenths,
            dash: None,
        });
    }

    /// Word-wraps `text` to `max` pixels; a word wider than that keeps its line.
    fn wrap(&self, text: &str, max: f32, size: u32, style: FontStyle) -> Vec<String> {
        let mut lines = Vec::new();
        let mut current = String::new();
        for word in text.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_owned()
            } else {
                format!("{current} {word}")
            };
            if (self.measure)(&candidate, size, style) > max && !current.is_empty() {
                lines.push(std::mem::replace(&mut current, word.to_owned()));
            } else {
                current = candidate;
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
        lines
    }

    /// Draws `text` from `(x, y)`, wrapped to `max` pixels; where the next thing starts.
    pub(super) fn paragraph(
        &mut self,
        (x, mut y): (f32, f32),
        text: &str,
        max: f32,
        (size, style, color): (u32, FontStyle, u32),
    ) -> f32 {
        for line in self.wrap(text, max, size, style) {
            self.runs(x, y + baseline(size), &[run(line, size, style, color)]);
            y += line_height(size);
        }
        y
    }

    /// The document's name in the top right corner, with `letter-spacing: 1px` after every
    /// letter; how wide it is.
    pub(super) fn title(&mut self, y: f32, text: &str, size: u32) -> f32 {
        let letters: Vec<_> = (text.chars())
            .map(|letter| {
                let letter = letter.to_string();
                let width = (self.measure)(&letter, size, FontStyle::Bold) + 1.0;
                (letter, width)
            })
            .collect();
        let width = letters.iter().map(|(_, width)| width).sum();
        let mut caret = RIGHT - width;
        for (letter, width) in letters {
            let letter = run(letter, size, FontStyle::Bold, BLUE);
            self.runs(caret, y + baseline(size), &[letter]);
            caret += width;
        }
        width
    }

    /// An auto-width table's columns: each as wide as its longest line and its share of what is
    /// left over, or narrowed towards its longest word. `rows` are cells with the padding of
    /// their two sides together; a cell over several columns widens none.
    pub(super) fn columns<'c>(&self, rows: impl Iterator<Item = (&'c [Cell], f32)>) -> Columns {
        let (mut max, mut min) = (Vec::<f32>::new(), Vec::<f32>::new());
        for (cells, pad) in rows {
            max.resize(max.len().max(cells.len()), 0.0);
            min.resize(max.len(), 0.0);
            for (column, line) in placed(cells)
                .filter(|(_, cell)| cell.span == 1)
                .flat_map(|(column, cell)| cell.lines.iter().map(move |line| (column, line)))
            {
                max[column] = max[column].max(self.width(line) + pad);
                for (text, size, style, _) in line {
                    for word in text.split_whitespace() {
                        let word = (self.measure)(word, *size, *style) + pad;
                        min[column] = min[column].max(word);
                    }
                }
            }
        }
        let (sum_max, sum_min): (f32, f32) = (max.iter().sum(), min.iter().sum());
        let widths: Vec<f32> = if sum_max <= CONTENT {
            max.iter()
                .map(|w| w + (CONTENT - sum_max) * w / sum_max.max(1.0))
                .collect()
        } else if sum_min < CONTENT {
            let share = (CONTENT - sum_min) / (sum_max - sum_min).max(1.0);
            max.iter()
                .zip(&min)
                .map(|(max, min)| min + (max - min) * share)
                .collect()
        } else {
            min
        };
        let edges = std::iter::once(LEFT)
            .chain(widths.iter().scan(LEFT, |x, w| {
                *x += w;
                Some(*x)
            }))
            .collect();
        Columns { widths, edges }
    }

    /// One table row, its cells wrapped to their columns and centred down it, `pad` above and
    /// beside them; its height.
    pub(super) fn row(
        &mut self,
        columns: &Columns,
        y: f32,
        cells: &[Cell],
        pad: (f32, f32),
        band: bool,
    ) -> f32 {
        let wrapped: Vec<Vec<Vec<Run>>> = placed(cells)
            .map(|(column, cell)| {
                let width: f32 = columns.widths[column..column + cell.span].iter().sum();
                let room = width - 2.0 * pad.1;
                cell.lines
                    .iter()
                    .flat_map(|line| match line.as_slice() {
                        [(text, size, style, color)] if self.width(line) > room => self
                            .wrap(text, room, *size, *style)
                            .into_iter()
                            .map(|text| vec![run(text, *size, *style, *color)])
                            .collect(),
                        _ => vec![line.clone()],
                    })
                    .collect()
            })
            .collect();
        let heights: Vec<f32> = wrapped
            .iter()
            .map(|lines| {
                lines
                    .iter()
                    .map(|line| line.iter().map(|r| line_height(r.1)).fold(0.0, f32::max))
                    .sum::<f32>()
            })
            .collect();
        let height = heights.iter().copied().fold(0.0, f32::max) + 2.0 * pad.0;
        if band {
            self.fill((LEFT, y, CONTENT, height), BAND);
        }
        for ((column, cell), (lines, inside)) in placed(cells).zip(wrapped.iter().zip(heights)) {
            let (x0, x1) = (columns.edges[column], columns.edges[column + cell.span]);
            self.stroke((x0, y, x1 - x0, height), GRID, 10);
            let mut ty = y + (height - inside) / 2.0;
            for line in lines {
                let size = line.iter().map(|r| r.1).max().unwrap_or(14);
                self.aligned(
                    (x0 + pad.1, x1 - pad.1),
                    ty + baseline(size),
                    cell.align,
                    line,
                );
                ty += line_height(size);
            }
        }
        height
    }

    /// "For <shop>", room to sign, and who signs, at the right; where the next thing starts.
    pub(super) fn signature(&mut self, y: f32, shop: &str, signs: &str) -> f32 {
        use FontStyle::{Bold, Regular};
        let line = line_height(11);
        self.aligned(
            (LEFT, RIGHT),
            y + baseline(11),
            TextAlign::Right,
            &[run("For ", 11, Regular, INK), run(shop, 11, Bold, INK)],
        );
        for (row, text) in [(2.0, "______________________"), (3.0, signs)] {
            self.aligned(
                (LEFT, RIGHT),
                y + row * line + baseline(11),
                TextAlign::Right,
                &[run(text, 11, Regular, INK)],
            );
        }
        y + 4.0 * line
    }

    /// The picture, once everything down to `y` is drawn: the paper's border (1.5px #334155,
    /// radius 6), then `htmlToPNG`'s height: +8, at least 128.
    pub(super) fn finish(mut self, y: f32) -> BillImage {
        let bottom = y + 26.0 + 1.5;
        self.ops.push(DrawOp::RoundRect {
            x: px(20.0 + 0.75),
            y: 1,
            w: px(720.0 - 1.5),
            h: px(bottom - 1.5),
            radius: 6,
            fill: None,
            stroke: Some((0x334155, 15)),
            dash: None,
        });
        let height = px(bottom.max(120.0)) + 8;
        let mut ops = vec![DrawOp::FillRect {
            x: 0,
            y: 0,
            w: BILL_IMAGE_WIDTH,
            h: height,
            color: 0xffffff,
        }];
        ops.append(&mut self.ops);
        BillImage {
            width: BILL_IMAGE_WIDTH,
            height,
            scale: BILL_IMAGE_SCALE,
            ops,
        }
    }
}
