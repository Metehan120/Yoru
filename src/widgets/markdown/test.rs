use pulldown_cmark::Alignment;
use yoru_core::testing::tree_with_gpu;

use super::{Markdown, MarkdownImage, parse::Block, parse::parse};

const SOURCE: &str = "\
| name | **count** |
|:-----|----------:|
| milk | 2 |
| eggs |
";

#[test]
fn a_table_is_read_as_its_head_and_rows() {
    let blocks = parse(SOURCE);
    let [Block::Table { align, head, rows }] = &blocks[..] else {
        panic!("{blocks:?}");
    };
    assert_eq!(align, &[Alignment::Left, Alignment::Right]);
    assert_eq!((head.len(), head[0][0].text.as_str()), (2, "name"));
    assert!(head[1][0].bold);
    // a row with a cell missing is filled up
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[1].len(), rows[1][1].len()), (2, 0));
}

#[test]
fn the_cells_of_a_table_are_laid_out_in_columns() {
    let Some(mut tree) = tree_with_gpu(400, 300) else {
        return;
    };
    Markdown::new(SOURCE).build(&mut tree.ui());
    // once more, for what is sized from the frame before
    for _ in 0..3 {
        tree.prepare();
    }
    let at = |text: &str| {
        let shown = tree.scene.layers.iter().flat_map(|layer| &layer.texts);
        let found = shown.into_iter().find(|item| item.text.as_str() == text);
        found.unwrap_or_else(|| panic!("{text} is not drawn")).pos
    };
    let (name, count, milk, two) = (at("name"), at("count"), at("milk"), at("2"));
    assert_eq!((name[1], milk[1]), (count[1], two[1]));
    assert_eq!((name[0], count[0]), (milk[0], two[0]));
    assert!(count[0] > name[0] && milk[1] > name[1]);
    assert!(at("eggs")[1] > milk[1]);
}

#[test]
fn footnotes_go_at_the_end_in_the_order_they_are_referred_to() {
    let blocks = parse("one[^b] two[^a]\n\n[^a]: second\n[^b]: first\n[^c]: unused\n");
    let [
        Block::Paragraph(runs),
        Block::Rule,
        Block::List {
            start: Some(1),
            items,
        },
    ] = &blocks[..]
    else {
        panic!("{blocks:?}");
    };
    let text: String = runs.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(text, "one[1] two[2]");
    let said = |at: usize| match &items[at].blocks[..] {
        [Block::Paragraph(runs)] => runs[0].text.as_str(),
        other => panic!("{other:?}"),
    };
    assert_eq!((items.len(), said(0), said(1)), (2, "first", "second"));
}

#[test]
fn alerts_and_definitions_are_read() {
    let blocks = parse("> [!WARNING]\n> hot\n\nterm\n: meaning\n");
    let [
        Block::Quote(inner),
        Block::Paragraph(term),
        Block::Definition(meaning),
    ] = &blocks[..]
    else {
        panic!("{blocks:?}");
    };
    assert!(
        matches!(&inner[0], Block::Paragraph(runs) if runs[0].text == "Warning" && runs[0].bold)
    );
    assert!(term[0].bold && term[0].text == "term");
    assert_eq!(meaning.len(), 1);
}

#[test]
fn front_matter_is_left_out_and_html_shows_as_written() {
    let blocks = parse("---\ntitle: x\n---\n\n<!-- hidden -->\n\na<!-- b -->c<br>d\n");
    let text = |block: &Block| match block {
        Block::Paragraph(runs) => runs.iter().map(|run| run.text.as_str()).collect::<String>(),
        _ => panic!("{blocks:?}"),
    };
    let shown: Vec<String> = blocks.iter().map(text).collect();
    assert_eq!(shown, ["<!-- hidden -->", "a<!-- b -->c<br>d"]);
}

#[test]
fn an_image_keeps_its_description_and_address() {
    let blocks = parse("![a cat](cat.png) [![badge](b.png)](page)");
    let [Block::Paragraph(runs)] = &blocks[..] else {
        panic!("{blocks:?}");
    };
    let seen: Vec<_> = runs
        .iter()
        .filter_map(|run| {
            Some((
                run.text.as_str(),
                run.image.as_deref()?,
                run.link.as_deref()?,
            ))
        })
        .collect();
    assert_eq!(
        seen,
        [("a cat", "cat.png", "cat.png"), ("badge", "b.png", "page")]
    );
}

#[test]
fn a_wide_image_is_made_to_fit() {
    let Some(mut tree) = tree_with_gpu(400, 300) else {
        return;
    };
    let notes = Markdown::new("![wide](wide)")
        .width(yoru_core::utils::Size::Px(200.0))
        .images(|_| {
            Some(MarkdownImage {
                rgba: std::sync::Arc::new(vec![255; 800 * 400 * 4]),
                width: 800,
                height: 400,
            })
        })
        .build(&mut tree.ui());
    for _ in 0..3 {
        tree.prepare();
    }
    // the column, the room for the image, and the image
    let ui = tree.ui();
    let column = ui.children(notes.root)[0];
    let room = ui.children(column)[0];
    let image = ui.children(room)[0];
    assert_eq!(ui.area(image).unwrap().size.get(), [200.0, 100.0]);
}
