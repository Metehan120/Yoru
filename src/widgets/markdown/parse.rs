//! Markdown to a small tree of blocks, read with `pulldown-cmark`. The widget draws this tree,
//! so what is drawn can be tested without a window.

use pulldown_cmark::{Alignment, Event, Options, Parser, Tag, TagEnd};

/// The runs of each cell of one row.
pub(crate) type Row = Vec<Vec<Run>>;

/// A piece of a line, in one style.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<String>,
}

/// One entry of a list. `checked` is set for a task (`- [x]`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Item {
    pub checked: Option<bool>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Block {
    Heading(u8, Vec<Run>),
    Paragraph(Vec<Run>),
    Code(String),
    Quote(Vec<Block>),
    /// `start` is the number of the first entry of an ordered list.
    List {
        start: Option<u64>,
        items: Vec<Item>,
    },
    Rule,
    /// Every row has as many cells as `align`, which says where each column sits.
    Table {
        align: Vec<Alignment>,
        head: Row,
        rows: Vec<Row>,
    },
}

pub(crate) fn parse(source: &str) -> Vec<Block> {
    let options =
        Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_TABLES;
    let mut b = Builder::default();
    b.blocks.push(Vec::new());
    for event in Parser::new_ext(source, options) {
        b.event(event);
    }
    b.flush();
    b.blocks.pop().unwrap_or_default()
}

#[derive(Default)]
struct Builder {
    /// The blocks of the document, and of each quote and list entry open inside it.
    blocks: Vec<Vec<Block>>,
    /// The lists open, and their entries so far.
    lists: Vec<(Option<u64>, Vec<Item>)>,
    /// Whether each open list entry is a task, and if it is checked.
    checked: Vec<Option<bool>>,
    /// The line being read: a paragraph, a heading or the text of an entry.
    runs: Vec<Run>,
    heading: Option<u8>,
    code: Option<String>,
    bold: u32,
    italic: u32,
    strike: u32,
    links: Vec<String>,
    /// The table being read, as its columns and rows so far, and the row being read.
    table: Option<(Vec<Alignment>, Vec<Row>)>,
    cells: Row,
}

impl Builder {
    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => match &mut self.code {
                Some(code) => code.push_str(&text),
                None => self.run(text.to_string(), false),
            },
            Event::Code(text) => self.run(text.to_string(), true),
            Event::SoftBreak => self.run(" ".into(), false),
            Event::HardBreak => self.run("\n".into(), false),
            Event::Rule => {
                self.flush();
                self.push(Block::Rule);
            }
            Event::TaskListMarker(done) => {
                if let Some(last) = self.checked.last_mut() {
                    *last = Some(done);
                }
            }
            // raw HTML has no meaning here, so it is shown as the text it is
            Event::Html(text) | Event::InlineHtml(text) => self.run(text.to_string(), false),
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph => self.flush(),
            Tag::Heading { level, .. } => {
                self.flush();
                self.heading = Some(level as u8);
            }
            Tag::BlockQuote(_) => {
                self.flush();
                self.blocks.push(Vec::new());
            }
            Tag::CodeBlock(_) => {
                self.flush();
                self.code = Some(String::new());
            }
            Tag::List(start) => {
                self.flush();
                self.lists.push((start, Vec::new()));
            }
            Tag::Item => {
                self.flush();
                self.blocks.push(Vec::new());
                self.checked.push(None);
            }
            Tag::Table(align) => {
                self.flush();
                self.table = Some((align, Vec::new()));
            }
            Tag::Emphasis => self.italic += 1,
            Tag::Strong => self.bold += 1,
            Tag::Strikethrough => self.strike += 1,
            Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. } => {
                self.links.push(dest_url.to_string())
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => self.flush(),
            TagEnd::Heading(_) => {
                let level = self.heading.take().unwrap_or(1);
                let runs = std::mem::take(&mut self.runs);
                self.push(Block::Heading(level, runs));
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                let inner = self.blocks.pop().unwrap_or_default();
                self.push(Block::Quote(inner));
            }
            TagEnd::CodeBlock => {
                let code = self.code.take().unwrap_or_default();
                self.push(Block::Code(code.trim_end_matches('\n').to_string()));
            }
            TagEnd::List(_) => {
                if let Some((start, items)) = self.lists.pop() {
                    self.push(Block::List { start, items });
                }
            }
            TagEnd::Item => {
                // a tight list has its text in the entry itself, with no paragraph around it
                self.flush();
                let blocks = self.blocks.pop().unwrap_or_default();
                let checked = self.checked.pop().flatten();
                if let Some((_, items)) = self.lists.last_mut() {
                    items.push(Item { checked, blocks });
                }
            }
            TagEnd::TableCell => self.cells.push(std::mem::take(&mut self.runs)),
            // the head has its cells with no row around them
            TagEnd::TableHead | TagEnd::TableRow => {
                if let Some((_, rows)) = &mut self.table {
                    rows.push(std::mem::take(&mut self.cells));
                }
            }
            TagEnd::Table => {
                if let Some((align, mut rows)) = self.table.take()
                    && !rows.is_empty()
                {
                    let head = rows.remove(0);
                    self.push(Block::Table { align, head, rows });
                }
            }
            TagEnd::Emphasis => self.italic = self.italic.saturating_sub(1),
            TagEnd::Strong => self.bold = self.bold.saturating_sub(1),
            TagEnd::Strikethrough => self.strike = self.strike.saturating_sub(1),
            TagEnd::Link | TagEnd::Image => {
                self.links.pop();
            }
            _ => {}
        }
    }

    fn run(&mut self, text: String, code: bool) {
        self.runs.push(Run {
            text,
            bold: self.bold > 0,
            italic: self.italic > 0,
            strike: self.strike > 0,
            code,
            link: self.links.last().cloned(),
        });
    }

    /// Ends the paragraph being read, if there is one.
    fn flush(&mut self) {
        if self.heading.is_none() && !self.runs.is_empty() {
            let runs = std::mem::take(&mut self.runs);
            self.push(Block::Paragraph(runs));
        }
    }

    fn push(&mut self, block: Block) {
        if let Some(blocks) = self.blocks.last_mut() {
            blocks.push(block);
        }
    }
}
