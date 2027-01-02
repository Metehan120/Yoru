//! Markdown to a small tree of blocks, read with `pulldown-cmark`. The widget draws this tree,
//! so what is drawn can be tested without a window.

use pulldown_cmark::{Alignment, BlockQuoteKind, Event, Options, Parser, Tag, TagEnd};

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
    /// The address of an image, which `text` describes.
    pub image: Option<String>,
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
    /// What a term means, set in under it.
    Definition(Vec<Block>),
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
    let options = Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_DEFINITION_LIST
        // for `> [!NOTE]` and the like
        | Options::ENABLE_GFM
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS;
    let mut b = Builder::default();
    b.blocks.push(Vec::new());
    for event in Parser::new_ext(source, options) {
        b.event(event);
    }
    b.flush();
    let mut blocks = b.blocks.pop().unwrap_or_default();
    append_footnotes(&mut blocks, b.footnotes, b.referenced);
    blocks
}

/// The footnotes go at the end, numbered in the order they are first referred to. One that
/// nothing refers to is left out.
fn append_footnotes(
    blocks: &mut Vec<Block>,
    mut footnotes: Vec<(String, Vec<Block>)>,
    referenced: Vec<String>,
) {
    if referenced.is_empty() {
        return;
    }
    let items = referenced.iter().map(|name| {
        let found = footnotes.iter_mut().find(|(at, _)| at == name);
        Item {
            checked: None,
            blocks: found.map_or_else(Vec::new, |(_, blocks)| std::mem::take(blocks)),
        }
    });
    let items = items.collect();
    blocks.push(Block::Rule);
    blocks.push(Block::List {
        start: Some(1),
        items,
    });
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
    /// The image being read, as its address and its description so far.
    image: Option<(String, String)>,
    /// The HTML block being read.
    html: Option<String>,
    metadata: bool,
    /// The footnotes by name, and the names in the order they were referred to.
    footnotes: Vec<(String, Vec<Block>)>,
    referenced: Vec<String>,
    /// The names of the footnotes open.
    defining: Vec<String>,
}

impl Builder {
    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            // front matter is for whatever made the file
            Event::Text(_) if self.metadata => {}
            Event::Text(text) => match (&mut self.code, &mut self.image) {
                (Some(code), _) => code.push_str(&text),
                (None, Some((_, alt))) => alt.push_str(&text),
                (None, None) => self.run(text.to_string(), false),
            },
            Event::FootnoteReference(name) => {
                let found = self.referenced.iter().position(|at| *at == *name);
                let number = found.unwrap_or_else(|| {
                    self.referenced.push(name.to_string());
                    self.referenced.len() - 1
                }) + 1;
                self.run(format!("[{number}]"), false);
            }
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
            // raw HTML has no meaning here, so it is shown as the text it is, but for comments
            // and line breaks
            Event::Html(text) => match &mut self.html {
                Some(html) => html.push_str(&text),
                None => self.run(text.to_string(), false),
            },
            Event::InlineHtml(text) => {
                let text = readable(&text);
                if !text.is_empty() {
                    self.run(text, false);
                }
            }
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
            Tag::BlockQuote(kind) => {
                self.flush();
                self.blocks.push(Vec::new());
                if let Some(kind) = kind {
                    let title = match kind {
                        BlockQuoteKind::Note => "Note",
                        BlockQuoteKind::Tip => "Tip",
                        BlockQuoteKind::Important => "Important",
                        BlockQuoteKind::Warning => "Warning",
                        BlockQuoteKind::Caution => "Caution",
                    };
                    self.bold += 1;
                    self.run(title.into(), false);
                    self.bold -= 1;
                    self.flush();
                }
            }
            Tag::HtmlBlock => {
                self.flush();
                self.html = Some(String::new());
            }
            Tag::MetadataBlock(_) => self.metadata = true,
            Tag::FootnoteDefinition(name) => {
                self.flush();
                self.defining.push(name.to_string());
                self.blocks.push(Vec::new());
            }
            Tag::DefinitionList => self.flush(),
            Tag::DefinitionListTitle => {
                self.flush();
                self.bold += 1;
            }
            Tag::DefinitionListDefinition => {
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
            Tag::Link { dest_url, .. } => self.links.push(dest_url.to_string()),
            Tag::Image { dest_url, .. } => {
                self.image = Some((dest_url.to_string(), String::new()));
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
            TagEnd::Link => {
                self.links.pop();
            }
            TagEnd::Image => {
                if let Some((url, alt)) = self.image.take() {
                    self.run(alt, false);
                    if let Some(run) = self.runs.last_mut() {
                        // outside of a link, its description leads to it
                        run.link.get_or_insert_with(|| url.clone());
                        run.image = Some(url);
                    }
                }
            }
            TagEnd::HtmlBlock => {
                let html = readable(&self.html.take().unwrap_or_default());
                if !html.is_empty() {
                    self.run(html, false);
                    self.flush();
                }
            }
            TagEnd::MetadataBlock(_) => self.metadata = false,
            TagEnd::FootnoteDefinition => {
                self.flush();
                let blocks = self.blocks.pop().unwrap_or_default();
                if let Some(name) = self.defining.pop() {
                    self.footnotes.push((name, blocks));
                }
            }
            TagEnd::DefinitionListTitle => {
                self.flush();
                self.bold = self.bold.saturating_sub(1);
            }
            TagEnd::DefinitionListDefinition => {
                self.flush();
                let inner = self.blocks.pop().unwrap_or_default();
                self.push(Block::Definition(inner));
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
            image: None,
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

/// HTML without its comments, and with `<br>` as a new line.
fn readable(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some((before, comment)) = rest.split_once("<!--") {
        out.push_str(before);
        rest = comment.split_once("-->").map_or("", |(_, after)| after);
    }
    out.push_str(rest);
    for br in ["<br>", "<br/>", "<br />"] {
        out = out.replace(br, "\n");
    }
    if out.trim().is_empty() && !out.contains('\n') {
        out.clear();
    }
    out.trim_end_matches(' ').to_string()
}
