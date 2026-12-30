//! A small writer for text-only A4 PDFs using the built-in Times fonts.

use pdf_writer::{Content, Name, Pdf, Rect, Ref, Str};

const WIDTH: f32 = 595.0;
const HEIGHT: f32 = 842.0;
const MARGIN: f32 = 56.0;
const LINE: f32 = 17.0;
/// Characters that fit across a page in 12 pt Times, on the safe side.
const WRAP: usize = 86;

struct Line {
    text: Vec<u8>,
    size: f32,
    bold: bool,
    y: f32,
}

pub struct Document {
    pages: Vec<Vec<Line>>,
    y: f32,
    replaced: bool,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    pub fn new() -> Self {
        Document {
            pages: vec![Vec::new()],
            y: HEIGHT - MARGIN,
            replaced: false,
        }
    }

    /// The fonts cover Latin-1 only; anything else becomes `?`.
    fn encode(&mut self, text: &str) -> Vec<u8> {
        text.chars()
            .map(|c| match u32::from(c) {
                code @ (0x20..=0x7E | 0xA0..=0xFF) => code as u8,
                _ => {
                    self.replaced = true;
                    b'?'
                }
            })
            .collect()
    }

    fn push(&mut self, text: &str, size: f32, bold: bool) {
        if self.y < MARGIN {
            self.pages.push(Vec::new());
            self.y = HEIGHT - MARGIN;
        }
        let line = Line {
            text: self.encode(text),
            size,
            bold,
            y: self.y,
        };
        if let Some(page) = self.pages.last_mut() {
            page.push(line);
        }
        self.y -= LINE.max(size * 1.4);
    }

    pub fn title(&mut self, text: &str) {
        self.push(text, 20.0, true);
        self.gap();
    }

    pub fn heading(&mut self, text: &str) {
        self.push(text, 12.0, true);
    }

    pub fn line(&mut self, text: &str) {
        self.paragraph(text);
    }

    pub fn paragraph(&mut self, text: &str) {
        for line in wrap(text, WRAP) {
            self.push(&line, 12.0, false);
        }
    }

    pub fn gap(&mut self) {
        self.y -= LINE / 2.0;
    }

    pub fn replaced_characters(&self) -> bool {
        self.replaced
    }

    pub fn finish(self) -> Vec<u8> {
        let mut next = 0;
        let mut reference = || {
            next += 1;
            Ref::new(next)
        };
        let (catalog, tree, regular, bold) = (reference(), reference(), reference(), reference());
        let ids: Vec<(Ref, Ref)> = self
            .pages
            .iter()
            .map(|_| (reference(), reference()))
            .collect();

        let mut pdf = Pdf::new();
        pdf.catalog(catalog).pages(tree);
        pdf.pages(tree)
            .kids(ids.iter().map(|(page, _)| *page))
            .count(ids.len() as i32);
        for (font, base) in [(regular, b"Times-Roman".as_slice()), (bold, b"Times-Bold")] {
            pdf.type1_font(font)
                .base_font(Name(base))
                .encoding_predefined(Name(b"WinAnsiEncoding"));
        }

        for (lines, (page_id, content_id)) in self.pages.iter().zip(&ids) {
            let mut page = pdf.page(*page_id);
            page.parent(tree)
                .media_box(Rect::new(0.0, 0.0, WIDTH, HEIGHT))
                .contents(*content_id);
            page.resources()
                .fonts()
                .pair(Name(b"R"), regular)
                .pair(Name(b"B"), bold);
            drop(page);

            let mut content = Content::new();
            for line in lines {
                content.begin_text();
                content.set_font(Name(if line.bold { b"B" } else { b"R" }), line.size);
                content.next_line(MARGIN, line.y);
                content.show(Str(&line.text));
                content.end_text();
            }
            pdf.stream(*content_id, &content.finish());
        }
        pdf.finish()
    }
}

/// Breaks text at spaces so no line is longer than `width` characters.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let mut word: Vec<char> = word.chars().collect();
        loop {
            let current = lines.last_mut().expect("never empty");
            let used = current.chars().count();
            let space = usize::from(used > 0);
            if used + space + word.len() <= width {
                if space == 1 {
                    current.push(' ');
                }
                current.extend(word.iter());
                break;
            }
            if used > 0 {
                lines.push(String::new());
            } else {
                // A single word longer than the line has to be cut.
                current.extend(word.drain(..width));
                lines.push(String::new());
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_long_text_and_adds_pages() {
        assert!(wrap(&"x".repeat(200), 80).iter().all(|l| l.len() <= 80));
        let mut document = Document::new();
        document.paragraph(&"word ".repeat(2000));
        assert!(document.pages.len() > 1);
        assert!(document.finish().starts_with(b"%PDF"));
    }
}
