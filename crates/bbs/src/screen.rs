//! A screen of characters in the colours of the C64.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Color {
    Black,
    White,
    Red,
    Cyan,
    Purple,
    Green,
    Blue,
    Yellow,
    Orange,
    Brown,
    LightRed,
    DarkGrey,
    Grey,
    LightGreen,
    LightBlue,
    LightGrey,
}

impl Color {
    pub const ALL: [Self; 16] = [
        Self::Black, Self::White, Self::Red, Self::Cyan,
        Self::Purple, Self::Green, Self::Blue, Self::Yellow,
        Self::Orange, Self::Brown, Self::LightRed, Self::DarkGrey,
        Self::Grey, Self::LightGreen, Self::LightBlue, Self::LightGrey,
    ];

    /// As 0xRRGGBB, from the Colodore palette.
    pub const fn rgb(self) -> u32 {
        const RGB: [u32; 16] = [
            0x000000, 0xffffff, 0x813338, 0x75cec8, 0x8e3c97, 0x56ac4d, 0x2e2c9b, 0xedf171,
            0x8e5029, 0x553800, 0xc46c71, 0x4a4a4a, 0x7b7b7b, 0xa9ff9f, 0x706deb, 0xb2b2b2,
        ];
        RGB[self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub c: char,
    pub ink: Color,
    pub paper: Color,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    columns: usize,
    rows: usize,
    cells: Vec<Cell>,
    pub border: Color,
    /// Column and row.
    pub cursor: Option<(usize, usize)>,
}

const EMPTY: Cell = Cell { c: ' ', ink: Color::LightBlue, paper: Color::Black };

impl Screen {
    pub fn new(columns: usize, rows: usize) -> Self {
        Self { columns, rows, cells: vec![EMPTY; columns * rows], border: Color::Black, cursor: None }
    }

    pub fn columns(&self) -> usize {
        self.columns
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn row(&self, row: usize) -> &[Cell] {
        &self.cells[row * self.columns..][..self.columns]
    }

    pub fn clear(&mut self) {
        self.cells.fill(EMPTY);
        self.cursor = None;
    }

    /// What is outside the screen is left out.
    pub fn put(&mut self, column: usize, row: usize, cell: Cell) {
        if column < self.columns && row < self.rows {
            self.cells[row * self.columns + column] = cell;
        }
    }

    /// Print `text` over what is there, keeping the paper.
    pub fn print(&mut self, column: usize, row: usize, ink: Color, text: &str) {
        for (column, c) in (column..self.columns).zip(text.chars()) {
            if row < self.rows {
                let cell = &mut self.cells[row * self.columns + column];
                (cell.c, cell.ink) = (c, ink);
            }
        }
    }

    pub fn print_centered(&mut self, row: usize, ink: Color, text: &str) {
        self.print(self.columns.saturating_sub(text.chars().count()) / 2, row, ink, text);
    }

    pub fn fill(&mut self, column: usize, row: usize, width: usize, height: usize, cell: Cell) {
        for y in row..row + height {
            for x in column..column + width {
                self.put(x, y, cell);
            }
        }
    }

    /// Swap ink and paper.
    pub fn reverse(&mut self, column: usize, row: usize, width: usize) {
        if row < self.rows {
            let line = &mut self.cells[row * self.columns..][..self.columns];
            for cell in line.iter_mut().skip(column).take(width) {
                (cell.ink, cell.paper) = (cell.paper, cell.ink);
            }
        }
    }

    pub fn line(&mut self, row: usize, ink: Color) {
        self.print(0, row, ink, &"─".repeat(self.columns));
    }

    /// An empty box with a frame.
    pub fn frame(&mut self, column: usize, row: usize, width: usize, height: usize, ink: Color, paper: Color) {
        self.fill(column, row, width, height, Cell { c: ' ', ink, paper });
        let bar = "─".repeat(width.saturating_sub(2));
        self.print(column, row, ink, &format!("╭{bar}╮"));
        self.print(column, row + height - 1, ink, &format!("╰{bar}╯"));
        for y in row + 1..row + height - 1 {
            self.print(column, y, ink, "│");
            self.print(column + width - 1, y, ink, "│");
        }
    }

    pub fn text(&self) -> String {
        let line = |row| self.row(row).iter().map(|cell| cell.c).collect::<String>();
        (0..self.rows).map(|row| line(row).trim_end().to_owned() + "\n").collect()
    }
}

/// `text` in at most `width` characters.
pub fn cut(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }
    text.chars().take(width.saturating_sub(1)).chain(['…']).collect()
}

/// `text` in lines of at most `width` characters, broken between words if they fit.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        let mut used = 0;
        for word in paragraph.split_whitespace() {
            let mut word: Vec<char> = word.chars().collect();
            if used > 0 && used + 1 + word.len() > width {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            while word.len() > width {
                let rest = word.split_off(width);
                lines.push(word.into_iter().collect());
                word = rest;
            }
            if used > 0 {
                line.push(' ');
                used += 1;
            }
            used += word.len();
            line.extend(word);
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
#[path = "tests/screen_tests.rs"]
mod tests;
