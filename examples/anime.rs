use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    error::Error,
    io::Read,
    rc::Rc,
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

use serde_json::{Value, json};

use yoru::{
    app::{App, Waker},
    elements::{
        NodeId,
        frame::{Frame, Texture},
        layout::{GridLayout, HorizontalLayout, VerticalLayout},
        on_draw::OnDraw,
        text::Label,
    },
    input::{Key, NamedKey},
    ui::Ui,
    utils::{Color, Size, Vec2},
};

const BG: Color = Color::hex(0x0F1014);
const SIDEBAR: Color = Color::hex(0x17181E);
const IDLE: Color = Color::hex(0x22242C);
const CARD: Color = Color::hex(0x181A20);
const CARD_HOVER: Color = Color::hex(0x23262F);
const COVER_BG: Color = Color::hex(0x2A2D36);
const ACTIVE: Color = Color::hex(0x7C5CFF);
const ACTIVE_HOVER: Color = Color::hex(0x9479FF);
const WHITE: Color = Color::hex(0xFFFFFF);
const MUTED: Color = Color::hex(0x9A9DAA);

const COVER_W: u32 = 150;
const COVER_H: u32 = 212;
const CARD_W: f32 = COVER_W as f32;
const CARD_H: f32 = COVER_H as f32 + 72.0;
const GAP: f32 = 16.0;
const PANEL_W: f32 = 340.0;
const NAV: [&str; 4] = ["Trending", "Popular", "Search", "Favorites"];

// ---------------------------------------------------------------- data

#[derive(Clone)]
struct Show {
    id: u32,
    title: String,
    score: Option<u32>,
    episodes: Option<u32>,
    year: Option<u32>,
    genres: Vec<String>,
    description: String,
    cover_url: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Dest {
    Trending = 0,
    Popular = 1,
    Search = 2,
}

struct Req {
    dest: Dest,
    search: Option<String>,
}

enum Msg {
    Shows(Dest, Vec<Show>),
    Failed(String),
    Cover {
        id: u32,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
}

// ------------------------------------------------------ network (threads)

const QUERY: &str = r#"
query ($search: String, $sort: [MediaSort]) {
  Page(page: 1, perPage: 24) {
    media(type: ANIME, isAdult: false, search: $search, sort: $sort) {
      id
      title { romaji english }
      averageScore
      episodes
      seasonYear
      genres
      description(asHtml: false)
      coverImage { large }
    }
  }
}"#;

fn clean(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html
        .replace("<br>", " ")
        .replace("<br />", " ")
        .replace("<br/>", " ")
        .chars()
    {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn parse_show(m: &Value) -> Option<Show> {
    let title = m["title"]["english"]
        .as_str()
        .or_else(|| m["title"]["romaji"].as_str())?
        .to_string();

    Some(Show {
        id: m["id"].as_u64()? as u32,
        title,
        score: m["averageScore"].as_u64().map(|v| v as u32),
        episodes: m["episodes"].as_u64().map(|v| v as u32),
        year: m["seasonYear"].as_u64().map(|v| v as u32),
        genres: m["genres"]
            .as_array()
            .map(|g| {
                g.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
        description: clean(m["description"].as_str().unwrap_or("")),
        cover_url: m["coverImage"]["large"].as_str()?.to_string(),
    })
}

fn parse(body: &Value) -> Vec<Show> {
    body["data"]["Page"]["media"]
        .as_array()
        .map(|list| list.iter().filter_map(parse_show).collect())
        .unwrap_or_default()
}

fn fetch(dest: Dest, search: Option<&str>) -> Result<Vec<Show>, Box<dyn Error>> {
    let sort = match dest {
        Dest::Trending => "TRENDING_DESC",
        Dest::Popular => "POPULARITY_DESC",
        Dest::Search => "SEARCH_MATCH",
    };
    let mut variables = json!({ "sort": [sort] });
    if let Some(q) = search {
        variables["search"] = json!(q);
    }

    let body: Value = ureq::post("https://graphql.anilist.co")
        .send_json(json!({ "query": QUERY, "variables": variables }))?
        .into_json()?;
    Ok(parse(&body))
}

/// Downloads a cover and shrinks it to twice the card size, so it stays sharp but small.
fn download_cover(url: &str) -> Result<(u32, u32, Vec<u8>), Box<dyn Error>> {
    let mut bytes = Vec::new();
    ureq::get(url)
        .call()?
        .into_reader()
        .take(8_000_000)
        .read_to_end(&mut bytes)?;

    let image = image::load_from_memory(&bytes)?
        .resize_to_fill(
            COVER_W * 2,
            COVER_H * 2,
            image::imageops::FilterType::Triangle,
        )
        .to_rgba8();
    Ok((image.width(), image.height(), image.into_raw()))
}

fn worker(requests: Receiver<Req>, out: Sender<Msg>, waker: Waker) {
    let mut asked = HashSet::new();

    for req in requests {
        match fetch(req.dest, req.search.as_deref()) {
            Ok(shows) => {
                let _ = out.send(Msg::Shows(req.dest, shows.clone()));
                waker.request_redraw();

                // one thread per cover, each id only once
                for show in shows {
                    if !asked.insert(show.id) {
                        continue;
                    }
                    let (out, waker) = (out.clone(), waker.clone());
                    thread::spawn(move || {
                        if let Ok((width, height, rgba)) = download_cover(&show.cover_url) {
                            let _ = out.send(Msg::Cover {
                                id: show.id,
                                width,
                                height,
                                rgba,
                            });
                            waker.request_redraw();
                        }
                    });
                }
            }
            Err(e) => {
                let _ = out.send(Msg::Failed(e.to_string()));
                waker.request_redraw();
            }
        }
    }
}

// ------------------------------------------------------------ UI state

struct Card {
    node: NodeId,
    cover: NodeId,
    show: u32,
}

struct Grid {
    frame: NodeId, // the grid layout; cards are its children
    cards: Vec<Card>,
}

#[derive(Clone, Copy)]
struct Detail {
    panel: NodeId,
    title: NodeId,
    meta: NodeId,
    genres: NodeId,
    text: NodeId,
    fav: NodeId,
    fav_label: NodeId,
    close: NodeId,
}

struct SearchField {
    frame: NodeId,
    typed: NodeId,
    hint: NodeId,
}

/// Ids collected while the tree is built.
#[derive(Default)]
struct Built {
    nav: Vec<NodeId>,
    pages: Vec<NodeId>,
    grids: Vec<Rc<RefCell<Grid>>>,
    status: Option<NodeId>,
    field: Option<SearchField>,
    detail: Option<Detail>,
}

/// Shared by every callback.
struct State {
    waker: Waker,
    nav: Vec<NodeId>,
    pages: Vec<NodeId>,
    grids: Vec<Rc<RefCell<Grid>>>, // trending, popular, search, favorites
    status: NodeId,
    detail: Detail,
    covers: RefCell<HashMap<u32, (u32, u32, Arc<Vec<u8>>)>>,
    favorites: RefCell<Vec<Show>>,
    selected: RefCell<Option<Show>>,
}

type Cx = Rc<State>;

fn set_text(ui: &mut Ui, id: NodeId, s: &str) {
    if let Some(l) = ui.text_mut(id) {
        l.text = Arc::new(s.to_string());
    }
}

// ----------------------------------------------------------- widgets

fn card(ui: &mut Ui, cx: &Cx, show: &Show) -> Card {
    let mut frame = Frame::new(Size::Px(CARD_W), Size::Px(CARD_H), CARD).radius(10);
    frame.set_on_hover(|_, (style, _)| style.color = CARD_HOVER);
    frame.set_on_leave(|_, (style, _)| style.color = CARD);

    let (cx2, show2) = (cx.clone(), show.clone());
    frame.set_on_click(move |ui, _| select(ui, &cx2, &show2));

    let node = ui.frame(frame);
    let mut cover = None;
    ui.child_of(node, |ui| {
        let mut art = Frame::new(Size::Px(CARD_W), Size::Px(COVER_H as f32), COVER_BG).radius(10);
        // already downloaded? show it right away
        if let Some((w, h, pixels)) = cx.covers.borrow().get(&show.id) {
            art.texture = Texture::new(pixels.clone(), *w, *h);
        }
        cover = Some(ui.frame(art));

        let y = COVER_H as f32 + 6.0;
        ui.text_label(
            Label::new(
                show.title.clone(),
                Size::Px(CARD_W - 16.0),
                Size::Px(40.0),
                13.0,
                WHITE,
            )
            .at(Vec2::new(8.0, y)),
        );
        let info = match show.score {
            Some(s) => format!("{s}%"),
            None => "no score".to_string(),
        };
        ui.text_label(
            Label::new(info, Size::Px(CARD_W - 16.0), Size::Px(20.0), 12.0, MUTED)
                .at(Vec2::new(8.0, y + 44.0)),
        );
    });

    Card {
        node,
        cover: cover.unwrap(),
        show: show.id,
    }
}

fn add_cards(ui: &mut Ui, cx: &Cx, grid: &Rc<RefCell<Grid>>, shows: &[Show]) {
    let frame = grid.borrow().frame;
    let mut made = Vec::new();
    ui.child_of(frame, |ui| {
        for show in shows {
            made.push(card(ui, cx, show));
        }
    });

    grid.borrow_mut().cards.extend(made);
}

fn clear(ui: &mut Ui, grid: &Rc<RefCell<Grid>>) {
    for card in grid.borrow_mut().cards.drain(..) {
        ui.remove_element(card.node);
    }
}

fn rebuild_favorites(ui: &mut Ui, cx: &Cx) {
    let grid = cx.grids[3].clone();
    clear(ui, &grid);
    let favorites = cx.favorites.borrow().clone();
    add_cards(ui, cx, &grid, &favorites);
    cx.waker.request_redraw();
}

fn refresh_fav(ui: &mut Ui, cx: &Cx, id: u32) {
    let is_fav = cx.favorites.borrow().iter().any(|s| s.id == id);
    let text = if is_fav {
        "Remove favorite"
    } else {
        "Add to favorites"
    };
    set_text(ui, cx.detail.fav_label, text);
}

fn select(ui: &mut Ui, cx: &Cx, show: &Show) {
    *cx.selected.borrow_mut() = Some(show.clone());
    let d = cx.detail;

    if let Some(f) = ui.frame_mut(d.panel) {
        f.visible = true;
        f.geometry.width = Size::Px(PANEL_W);
    }

    let mut meta = Vec::new();
    if let Some(y) = show.year {
        meta.push(y.to_string());
    }
    if let Some(e) = show.episodes {
        meta.push(format!("{e} episodes"));
    }
    if let Some(s) = show.score {
        meta.push(format!("{s}% score"));
    }

    set_text(ui, d.title, &show.title);
    set_text(ui, d.meta, &meta.join("  ·  "));
    set_text(ui, d.genres, &show.genres.join(" · "));
    set_text(ui, d.text, &show.description);
    refresh_fav(ui, cx, show.id);
    cx.waker.request_redraw();
}

// ------------------------------------------------------------ layout

fn spacer(ui: &mut Ui, w: f32) {
    ui.frame(Frame::new(Size::Px(w), Size::Fill, BG));
}

fn heading(ui: &mut Ui, s: &str) {
    ui.text_label(Label::new(
        s.to_string(),
        Size::Fill,
        Size::Px(34.0),
        24.0,
        WHITE,
    ));
}

/// Wraps as the window changes size. Cards are added and removed later.
fn grid(ui: &mut Ui, b: &mut Built) {
    let frame = ui.grid(
        GridLayout::new(Size::Fill, Size::Auto)
            .min_cell(CARD_W)
            .gap(GAP),
        |_| {},
    );
    b.grids.push(Rc::new(RefCell::new(Grid {
        frame,
        cards: Vec::new(),
    })));
}

/// Pages sit on top of each other, only one is visible. Each one scrolls.
fn page(ui: &mut Ui, b: &mut Built, content: impl FnOnce(&mut Ui, &mut Built)) {
    let first = b.pages.is_empty();
    let id = ui.frame(
        Frame::new(Size::Fill, Size::Fill, BG)
            .scrollable(true)
            .visible(first),
    );
    b.pages.push(id);

    ui.child_of(id, |ui| {
        ui.vertical(
            VerticalLayout::new(Size::Fill, Size::Auto).gap(12.0),
            |ui| {
                ui.frame(Frame::new(Size::Fill, Size::Px(8.0), BG));
                content(ui, b);
            },
        );
    });
}

fn sidebar(ui: &mut Ui, b: &mut Built) {
    let side = ui.frame(Frame::new(Size::Px(220.0), Size::Fill, SIDEBAR));

    ui.child_of(side, |ui| {
        ui.text_label(
            Label::new(
                "夜 Yoru".to_string(),
                Size::Fill,
                Size::Px(36.0),
                24.0,
                WHITE,
            )
            .at(Vec2::new(20.0, 20.0)),
        );

        let inner = ui
            .frame(Frame::new(Size::Px(196.0), Size::Px(190.0), SIDEBAR).at(Vec2::new(12.0, 76.0)));
        ui.child_of(inner, |ui| {
            ui.vertical(VerticalLayout::new(Size::Fill, Size::Fill).gap(8.0), |ui| {
                for (i, name) in NAV.into_iter().enumerate() {
                    let color = if i == 0 { ACTIVE } else { IDLE };
                    let item = ui.frame(Frame::new(Size::Fill, Size::Px(40.0), color).radius(8));
                    b.nav.push(item);
                    ui.child_of(item, |ui| {
                        ui.text_label(
                            Label::new(name.to_string(), Size::Fill, Size::Px(24.0), 15.0, WHITE)
                                .at(Vec2::new(14.0, 10.0)),
                        );
                    });
                }
            });
        });

        b.status = Some(
            ui.text_label(
                Label::new(String::new(), Size::Px(180.0), Size::Px(60.0), 12.0, MUTED)
                    .at(Vec2::new(20.0, 282.0)),
            ),
        );
    });
}

fn panel_label(text: &str, size: f32, color: Color, y: f32, h: f32) -> Label {
    Label::new(
        text.to_string(),
        Size::Px(PANEL_W - 40.0),
        Size::Px(h),
        size,
        color,
    )
    .at(Vec2::new(20.0, y))
}

fn detail_panel(ui: &mut Ui, b: &mut Built) {
    let panel = ui.frame(Frame::new(Size::Px(0.0), Size::Fill, SIDEBAR).visible(false));
    let inner = PANEL_W - 40.0;
    let mut ids = None;

    ui.child_of(panel, |ui| {
        let title = ui.text_label(panel_label("", 20.0, WHITE, 24.0, 64.0));
        let meta = ui.text_label(panel_label("", 13.0, MUTED, 96.0, 22.0));
        let genres = ui.text_label(panel_label("", 13.0, ACTIVE_HOVER, 120.0, 22.0));
        let text = ui.text_label(panel_label("", 13.0, WHITE, 152.0, 300.0));

        let fav = ui.frame(
            Frame::new(Size::Px(inner - 100.0 - 10.0), Size::Px(40.0), ACTIVE)
                .radius(8)
                .at(Vec2::new(20.0, 470.0)),
        );
        let mut fav_label = None;
        ui.child_of(fav, |ui| {
            fav_label = Some(
                ui.text_label(
                    Label::new(
                        "Add to favorites".to_string(),
                        Size::Fill,
                        Size::Px(24.0),
                        14.0,
                        WHITE,
                    )
                    .at(Vec2::new(14.0, 10.0)),
                ),
            );
        });

        let close = ui.frame(
            Frame::new(Size::Px(100.0), Size::Px(40.0), IDLE)
                .radius(8)
                .at(Vec2::new(20.0 + inner - 100.0, 470.0)),
        );
        ui.child_of(close, |ui| {
            ui.text_label(
                Label::new("Close".to_string(), Size::Fill, Size::Px(24.0), 14.0, WHITE)
                    .at(Vec2::new(28.0, 10.0)),
            );
        });

        ids = Some(Detail {
            panel,
            title,
            meta,
            genres,
            text,
            fav,
            fav_label: fav_label.unwrap(),
            close,
        });
    });

    b.detail = ids;
}

fn build(ui: &mut Ui) -> Built {
    let mut b = Built::default();
    let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));

    ui.child_of(root, |ui| {
        ui.horizontal(HorizontalLayout::new(Size::Fill, Size::Fill), |ui| {
            sidebar(ui, &mut b);
            spacer(ui, 20.0);

            let content = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));
            ui.child_of(content, |ui| {
                // same order as NAV
                page(ui, &mut b, |ui, b| {
                    heading(ui, "Trending now");
                    grid(ui, b);
                });
                page(ui, &mut b, |ui, b| {
                    heading(ui, "Most popular");
                    grid(ui, b);
                });
                page(ui, &mut b, |ui, b| {
                    heading(ui, "Search");

                    let frame = ui.frame(Frame::new(Size::Fill, Size::Px(44.0), IDLE).radius(8));
                    let mut ids = None;
                    ui.child_of(frame, |ui| {
                        let hint = ui.text_label(
                            Label::new(
                                "Type a title and press Enter".to_string(),
                                Size::Fill,
                                Size::Px(24.0),
                                15.0,
                                MUTED,
                            )
                            .at(Vec2::new(14.0, 10.0)),
                        );
                        let typed = ui.text_label(
                            Label::new(String::new(), Size::Fill, Size::Px(24.0), 15.0, WHITE)
                                .at(Vec2::new(14.0, 10.0)),
                        );
                        ids = Some(SearchField { frame, typed, hint });
                    });
                    b.field = ids;

                    grid(ui, b);
                });
                page(ui, &mut b, |ui, b| {
                    heading(ui, "Favorites");
                    grid(ui, b);
                });
            });

            spacer(ui, 20.0);
            detail_panel(ui, &mut b);
        });
    });
    b
}

// ----------------------------------------------------------- behaviour

fn wire(ui: &mut Ui, cx: &Cx, field: SearchField, requests: Sender<Req>, messages: Receiver<Msg>) {
    // navigation
    for (i, &id) in cx.nav.iter().enumerate() {
        let cx2 = cx.clone();
        if let Some(f) = ui.frame_mut(id) {
            f.set_on_click(move |ui, (style, _)| {
                for (n, &nav) in cx2.nav.iter().enumerate() {
                    if let Some(f) = ui.frame_mut(nav) {
                        f.style.color = if n == i { ACTIVE } else { IDLE };
                    }
                }
                style.color = ACTIVE; // our own copy is written back after the callback

                for (n, &page) in cx2.pages.iter().enumerate() {
                    if let Some(f) = ui.frame_mut(page) {
                        f.visible = n == i;
                    }
                }
                if i == 3 {
                    rebuild_favorites(ui, &cx2);
                }
                // hidden pages haven't been laid out, so draw again once this one has
                cx2.waker.request_redraw();
            });
        }
    }

    // favorite and close buttons
    let cx2 = cx.clone();
    if let Some(f) = ui.frame_mut(cx.detail.fav) {
        f.set_on_hover(|_, (style, _)| style.color = ACTIVE_HOVER);
        f.set_on_leave(|_, (style, _)| style.color = ACTIVE);
        f.set_on_click(move |ui, _| {
            let Some(show) = cx2.selected.borrow().clone() else {
                return;
            };
            {
                let mut favorites = cx2.favorites.borrow_mut();
                match favorites.iter().position(|s| s.id == show.id) {
                    Some(at) => {
                        favorites.remove(at);
                    }
                    None => favorites.push(show.clone()),
                }
            }
            refresh_fav(ui, &cx2, show.id);
            rebuild_favorites(ui, &cx2);
        });
    }

    let cx2 = cx.clone();
    if let Some(f) = ui.frame_mut(cx.detail.close) {
        f.set_on_hover(|_, (style, _)| style.color = CARD_HOVER);
        f.set_on_leave(|_, (style, _)| style.color = IDLE);
        f.set_on_click(move |ui, _| {
            if let Some(f) = ui.frame_mut(cx2.detail.panel) {
                f.visible = false;
                f.geometry.width = Size::Px(0.0);
            }
            cx2.waker.request_redraw();
        });
    }

    // search field
    let (cx2, SearchField { frame, typed, hint }) = (cx.clone(), field);
    let mut value = String::new();
    if let Some(f) = ui.frame_mut(frame) {
        f.set_on_key(move |ui, _, event| {
            match &event.logical_key {
                Key::Named(NamedKey::Backspace) => {
                    value.pop();
                }
                Key::Named(NamedKey::Enter) => {
                    let query = value.trim().to_string();
                    if !query.is_empty() {
                        set_text(ui, cx2.status, "Searching...");
                        let _ = requests.send(Req {
                            dest: Dest::Search,
                            search: Some(query),
                        });
                    }
                }
                _ => {
                    if let Some(t) = &event.text {
                        value.extend(t.chars().filter(|c| !c.is_control()));
                    }
                }
            }
            set_text(ui, typed, &value);
            if let Some(l) = ui.text_mut(hint) {
                l.visible = value.is_empty();
            }
        });
    }

    // messages from the network threads
    let cx2 = cx.clone();
    ui.add_on_draw(OnDraw::new(move |ui, _| {
        while let Ok(msg) = messages.try_recv() {
            match msg {
                Msg::Shows(dest, shows) => {
                    let grid = cx2.grids[dest as usize].clone();
                    clear(ui, &grid);
                    add_cards(ui, &cx2, &grid, &shows);

                    let status = if dest == Dest::Search {
                        format!("{} results", shows.len())
                    } else {
                        String::new()
                    };
                    set_text(ui, cx2.status, &status);
                    cx2.waker.request_redraw();
                }
                Msg::Failed(error) => {
                    set_text(ui, cx2.status, &format!("Could not load: {error}"));
                }
                Msg::Cover {
                    id,
                    width,
                    height,
                    rgba,
                } => {
                    let pixels = Arc::new(rgba);
                    cx2.covers
                        .borrow_mut()
                        .insert(id, (width, height, pixels.clone()));

                    for grid in &cx2.grids {
                        for card in &grid.borrow().cards {
                            if card.show != id {
                                continue;
                            }
                            if let Some(f) = ui.frame_mut(card.cover) {
                                f.texture = Texture::new(pixels.clone(), width, height);
                            }
                        }
                    }
                }
            }
        }
    }));
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut app = App::new();
    let waker = app.waker();

    let (request_tx, request_rx) = mpsc::channel::<Req>();
    let (message_tx, message_rx) = mpsc::channel::<Msg>();

    {
        let waker = waker.clone();
        thread::spawn(move || worker(request_rx, message_tx, waker));
    }
    let _ = request_tx.send(Req {
        dest: Dest::Trending,
        search: None,
    });
    let _ = request_tx.send(Req {
        dest: Dest::Popular,
        search: None,
    });

    app.setup(|ui| {
        let b = build(ui);

        let cx: Cx = Rc::new(State {
            waker: waker.clone(),
            nav: b.nav,
            pages: b.pages,
            grids: b.grids,
            status: b.status.unwrap(),
            detail: b.detail.unwrap(),
            covers: RefCell::new(HashMap::new()),
            favorites: RefCell::new(Vec::new()),
            selected: RefCell::new(None),
        });
        wire(ui, &cx, b.field.unwrap(), request_tx, message_rx);
    });

    app.run()?;
    Ok(())
}
