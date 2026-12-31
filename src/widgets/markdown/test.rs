use pulldown_cmark::Alignment;
use yoru_core::testing::tree_with_gpu;

use super::{Markdown, parse::Block, parse::parse};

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
