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
    FrameHandle, GridHandle, TextHandle, Ui,
    layout::{GridLayout, StackLayout},
    utils::{Color, Size, TextAlign, Vec2},
    widgets::{Button, ButtonHandle, ButtonStyle, Image, Panel, Rect, Text, TextInput},
    {App, Waker},
};

const BG: Color = Color::hex(0x0F1014);
const SIDEBAR: Color = Color::hex(0x17181E);
const IDLE: Color = Color::hex(0x22242C);
const CARD: Color = Color::hex(0x181A20);
const CARD_HOVER: Color = Color::hex(0x23262F);
const COVER_BG: Color = Color::hex(0x2A2D36);
const ACTIVE: Color = Color::hex(0xFFB454);
const ACTIVE_HOVER: Color = Color::hex(0xFFC474);
const ON_ACTIVE: Color = Color::hex(0x15130E);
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
    cover: FrameHandle,
    show: u32,
}

struct Grid {
    frame: GridHandle,
    cards: Vec<Card>,
}

#[derive(Clone, Copy)]
struct Detail {
    panel: FrameHandle,
    title: TextHandle,
    meta: TextHandle,
    genres: TextHandle,
    text: TextHandle,
    fav: ButtonHandle,
    close: ButtonHandle,
}

#[derive(Default)]
struct Built {
    nav: Vec<ButtonHandle>,
    pages: Vec<FrameHandle>,
    grids: Vec<Rc<RefCell<Grid>>>,
    status: Option<TextHandle>,
    detail: Option<Detail>,
}

struct State {
    waker: Waker,
    nav: Vec<ButtonHandle>,
    pages: Vec<FrameHandle>,
    grids: Vec<Rc<RefCell<Grid>>>,
    status: TextHandle,
    detail: Detail,
    covers: RefCell<HashMap<u32, (u32, u32, Arc<Vec<u8>>)>>,
    favorites: RefCell<Vec<Show>>,
    selected: RefCell<Option<Show>>,
}

type Cx = Rc<State>;

// ----------------------------------------------------------- widgets

fn card(ui: &mut Ui, cx: &Cx, show: &Show) -> Card {
    let (cx2, show2) = (cx.clone(), show.clone());
    let mut cover = None;

    Panel::new(Size::Px(CARD_W), Size::Px(CARD_H), CARD)
        .radius(10)
        .hover(CARD_HOVER)
        .on_click(move |ui| select(ui, &cx2, &show2))
        .build(ui, |ui| {
            let size = (Size::Px(CARD_W), Size::Px(COVER_H as f32));
            let art = match cx.covers.borrow().get(&show.id) {
                Some((w, h, pixels)) => Image::new(pixels.clone(), *w, *h)
                    .size(size.0, size.1)
                    .radius(10)
                    .build(ui),
                None => Rect::new(size.0, size.1, COVER_BG).radius(10).build(ui),
            };
            cover = Some(art);

            let y = COVER_H as f32 + 6.0;
            Text::new(&show.title)
                .font_size(13.0)
                .width(Size::Px(CARD_W - 16.0))
                .height(Size::Px(40.0))
                .at(Vec2::new(8.0, y))
                .build(ui);

            let info = match show.score {
                Some(s) => format!("{s}%"),
                None => "no score".to_string(),
            };
            Text::new(&info)
                .font_size(12.0)
                .color(MUTED)
                .width(Size::Px(CARD_W - 16.0))
                .height(Size::Px(20.0))
                .at(Vec2::new(8.0, y + 44.0))
                .build(ui);
        });

    Card {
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
    let frame = grid.borrow().frame;
    grid.borrow_mut().cards.clear();
    let _ = ui.clear_children(frame);
}

fn rebuild_favorites(ui: &mut Ui, cx: &Cx) {
    let grid = cx.grids[3].clone();
    clear(ui, &grid);
    let favorites = cx.favorites.borrow().clone();
    add_cards(ui, cx, &grid, &favorites);
    cx.waker.request_redraw();
}

fn nav_style(active: bool) -> ButtonStyle {
    ButtonStyle {
        background: if active { ACTIVE } else { IDLE },
        hover: if active { ACTIVE_HOVER } else { CARD_HOVER },
        border_color: if active { ACTIVE } else { IDLE },
        text: if active { ON_ACTIVE } else { WHITE },
        align: TextAlign::Left,
        padding: 14.0,
        ..ButtonStyle::default()
    }
}

fn nav_click(cx: &Cx, i: usize) -> impl FnMut(&mut Ui) + 'static {
    let cx = cx.clone();
    move |ui| {
        restyle_nav(ui, &cx, i);
        for (n, &page) in cx.pages.iter().enumerate() {
            Panel::set_visible(ui, page, n == i);
        }
        if i == 3 {
            rebuild_favorites(ui, &cx);
        }
        cx.waker.request_redraw();
    }
}

fn restyle_nav(ui: &mut Ui, cx: &Cx, active: usize) {
    for (i, handle) in cx.nav.iter().enumerate() {
        handle.set_style(ui, nav_style(i == active));
    }
}

fn fav_click(cx: &Cx) -> impl FnMut(&mut Ui) + 'static {
    let cx = cx.clone();
    move |ui| {
        let Some(show) = cx.selected.borrow().clone() else {
            return;
        };
        {
            let mut favorites = cx.favorites.borrow_mut();
            match favorites.iter().position(|s| s.id == show.id) {
                Some(at) => {
                    favorites.remove(at);
                }
                None => favorites.push(show.clone()),
            }
        }
        refresh_fav(ui, &cx, show.id);
        rebuild_favorites(ui, &cx);
    }
}

fn close_click(cx: &Cx) -> impl FnMut(&mut Ui) + 'static {
    let cx = cx.clone();
    move |ui| {
        Panel::set_visible(ui, cx.detail.panel, false);
        Panel::set_width(ui, cx.detail.panel, Size::Px(0.0));
        cx.waker.request_redraw();
    }
}

fn refresh_fav(ui: &mut Ui, cx: &Cx, id: u32) {
    let is_fav = cx.favorites.borrow().iter().any(|s| s.id == id);
    let text = if is_fav {
        "Remove favorite"
    } else {
        "Add to favorites"
    };
    cx.detail.fav.set_text(ui, text);
}

fn select(ui: &mut Ui, cx: &Cx, show: &Show) {
    *cx.selected.borrow_mut() = Some(show.clone());
    let d = cx.detail;

    Panel::set_visible(ui, d.panel, true);
    Panel::set_width(ui, d.panel, Size::Px(PANEL_W));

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

    d.title.set_text(ui, &show.title);
    d.meta.set_text(ui, &meta.join("  ·  "));
    d.genres.set_text(ui, &show.genres.join(" · "));
    d.text.set_text(ui, &show.description);
    refresh_fav(ui, cx, show.id);
    cx.waker.request_redraw();
}

// ------------------------------------------------------------ layout

fn heading(ui: &mut Ui, s: &str) {
    Text::new(s)
        .font_size(24.0)
        .height(Size::Px(34.0))
        .build(ui);
}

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

fn page(ui: &mut Ui, b: &mut Built, content: impl FnOnce(&mut Ui, &mut Built)) {
    let first = b.pages.is_empty();
    let id = Panel::new(Size::Fill, Size::Fill, BG)
        .scrollable(true)
        .visible(first)
        .build(ui, |ui| {
            ui.stack(
                StackLayout::vertical(Size::Fill, Size::Auto).gap(12.0),
                |ui| {
                    Rect::new(Size::Fill, Size::Px(8.0), BG).build(ui);
                    content(ui, b);
                },
            );
        });
    b.pages.push(id);
}

fn sidebar(ui: &mut Ui, b: &mut Built) {
    Panel::new(Size::Px(220.0), Size::Fill, SIDEBAR).build(ui, |ui| {
        Text::new("夜 Yoru")
            .font_size(24.0)
            .height(Size::Px(36.0))
            .at(Vec2::new(20.0, 20.0))
            .build(ui);

        Panel::new(Size::Px(196.0), Size::Px(190.0), SIDEBAR)
            .at(Vec2::new(12.0, 76.0))
            .build(ui, |ui| {
                ui.stack(
                    StackLayout::vertical(Size::Fill, Size::Fill).gap(8.0),
                    |ui| {
                        for (i, name) in NAV.into_iter().enumerate() {
                            let handle = Button::new(name, 196.0, 40.0)
                                .style(nav_style(i == 0))
                                .build(ui);
                            b.nav.push(handle);
                        }
                    },
                );
            });

        b.status = Some(
            Text::new("")
                .font_size(12.0)
                .color(MUTED)
                .width(Size::Px(180.0))
                .height(Size::Px(60.0))
                .at(Vec2::new(20.0, 282.0))
                .build(ui),
        );
    });
}

fn detail_panel(ui: &mut Ui, b: &mut Built) {
    let inner = PANEL_W - 40.0;
    let label = |text: &str, size: f32, color: Color, y: f32, h: f32| {
        Text::new(text)
            .font_size(size)
            .color(color)
            .width(Size::Px(inner))
            .height(Size::Px(h))
            .at(Vec2::new(20.0, y))
    };

    let mut parts = None;
    let panel = Panel::new(Size::Px(0.0), Size::Fill, SIDEBAR)
        .visible(false)
        .build(ui, |ui| {
            let title = label("", 20.0, WHITE, 24.0, 64.0).build(ui);
            let meta = label("", 13.0, MUTED, 96.0, 22.0).build(ui);
            let genres = label("", 13.0, ACTIVE_HOVER, 120.0, 22.0).build(ui);
            let text = label("", 13.0, WHITE, 152.0, 300.0).build(ui);

            let fav = Button::new("Add to favorites", inner - 110.0, 40.0)
                .at(Vec2::new(20.0, 470.0))
                .style(ButtonStyle {
                    background: ACTIVE,
                    hover: ACTIVE_HOVER,
                    border_color: ACTIVE,
                    text: ON_ACTIVE,
                    font_size: 14.0,
                    ..ButtonStyle::default()
                })
                .build(ui);
            let close = Button::new("Close", 100.0, 40.0)
                .at(Vec2::new(20.0 + inner - 100.0, 470.0))
                .style(ButtonStyle {
                    background: IDLE,
                    text: WHITE,
                    hover: CARD_HOVER,
                    border_color: IDLE,
                    font_size: 14.0,
                    ..ButtonStyle::default()
                })
                .build(ui);

            parts = Some((title, meta, genres, text, fav, close));
        });

    let (title, meta, genres, text, fav, close) = parts.unwrap();
    b.detail = Some(Detail {
        panel,
        title,
        meta,
        genres,
        text,
        fav,
        close,
    });
}

fn build(ui: &mut Ui, requests: Sender<Req>) -> Built {
    let mut b = Built::default();

    Panel::new(Size::Fill, Size::Fill, BG).build(ui, |ui| {
        ui.stack(StackLayout::horizontal(Size::Fill, Size::Fill), |ui| {
            sidebar(ui, &mut b);
            Rect::new(Size::Px(20.0), Size::Fill, BG).build(ui);

            Panel::new(Size::Fill, Size::Fill, BG).build(ui, |ui| {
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

                    let status = b.status.unwrap();
                    TextInput::new(480.0)
                        .placeholder("Type a title and press Enter")
                        .on_submit(move |ui, text| {
                            let query = text.trim().to_string();
                            if !query.is_empty() {
                                status.set_text(ui, "Searching...");
                                let _ = requests.send(Req {
                                    dest: Dest::Search,
                                    search: Some(query),
                                });
                            }
                        })
                        .build(ui);

                    grid(ui, b);
                });
                page(ui, &mut b, |ui, b| {
                    heading(ui, "Favorites");
                    grid(ui, b);
                });
            });

            Rect::new(Size::Px(20.0), Size::Fill, BG).build(ui);
            detail_panel(ui, &mut b);
        });
    });
    b
}

// ----------------------------------------------------------- behaviour

fn wire(ui: &mut Ui, cx: &Cx, messages: Receiver<Msg>) {
    for (i, handle) in cx.nav.iter().enumerate() {
        handle.set_on_click(ui, nav_click(cx, i));
    }
    cx.detail.fav.set_on_click(ui, fav_click(cx));
    cx.detail.close.set_on_click(ui, close_click(cx));

    let cx2 = cx.clone();
    ui.add_on_draw(move |ui| {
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
                    cx2.status.set_text(ui, &status);
                    cx2.waker.request_redraw();
                }
                Msg::Failed(error) => {
                    cx2.status.set_text(ui, &format!("Could not load: {error}"));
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
                            Image::set_pixels(ui, card.cover, pixels.clone(), width, height);
                        }
                    }
                }
            }
        }
    });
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
        let b = build(ui, request_tx);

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
        wire(ui, &cx, message_rx);
    });

    app.run()?;
    Ok(())
}
