//! What is behind the glass: four pages of cards side by side, painted once into one picture.

use yoru::utils::Vec2;

pub const PAGE: Vec2 = Vec2::new(1280.0, 1500.0);
pub const PAGES: usize = 4;
pub const COLUMNS: usize = 4;
pub const ROWS: usize = 5;
const FIRST: Vec2 = Vec2::new(40.0, 110.0);
const CELL: Vec2 = Vec2::new(300.0, 250.0);

type Rgb = [f32; 3];

struct Look {
    top: Rgb,
    bottom: Rgb,
    glow: Rgb,
    hue: f32,
}

const LOOKS: [Look; PAGES] = [
    Look {
        top: [0.13, 0.09, 0.30],
        bottom: [0.74, 0.30, 0.46],
        glow: [1.0, 0.62, 0.34],
        hue: 0.93,
    },
    Look {
        top: [0.03, 0.12, 0.22],
        bottom: [0.06, 0.42, 0.42],
        glow: [0.40, 0.98, 0.70],
        hue: 0.45,
    },
    Look {
        top: [0.22, 0.05, 0.09],
        bottom: [0.82, 0.32, 0.12],
        glow: [1.0, 0.82, 0.36],
        hue: 0.04,
    },
    Look {
        top: [0.05, 0.12, 0.36],
        bottom: [0.16, 0.50, 0.86],
        glow: [0.68, 0.90, 1.0],
        hue: 0.60,
    },
];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn scale(c: Rgb, by: f32) -> Rgb {
    c.map(|v| v * by)
}

fn hue(h: f32) -> Rgb {
    [0.0, 0.33, 0.67].map(|shift| 0.55 + 0.45 * (std::f32::consts::TAU * (h + shift)).cos())
}

fn hash(n: f32) -> f32 {
    ((n * 12.9898).sin() * 43758.547).rem_euclid(1.0)
}

/// How much of a pixel is inside, by its distance to the edge.
fn cover(distance: f32) -> f32 {
    (0.5 - distance).clamp(0.0, 1.0)
}

/// The distance to a rounded box, negative inside.
fn rounded(x: f32, y: f32, half: (f32, f32), radius: f32) -> f32 {
    let (qx, qy) = (x.abs() - half.0 + radius, y.abs() - half.1 + radius);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius
}

fn wallpaper(x: f32, y: f32, look: &Look) -> Rgb {
    let mut c = mix(look.top, look.bottom, (y / PAGE.y() * 1.25).min(1.0));
    let moon = (x - 930.0).hypot(y - 250.0);
    let halo = 0.55 * (-moon * moon / 60000.0).exp();
    c = std::array::from_fn(|i| c[i] + look.glow[i] * halo);
    c = mix(c, mix(look.glow, [1.0; 3], 0.35), cover(moon - 64.0));
    for hill in 0..5 {
        let f = hill as f32;
        let top = 520.0
            + 210.0 * f
            + 36.0 * (x * 0.0061 + f * 2.1).sin()
            + 16.0 * (x * 0.0147 + f * 4.7).sin();
        c = mix(c, scale(look.bottom, 0.72 - 0.12 * f), cover(top - y));
    }
    c
}

/// The picture on a card, with `x` and `y` from 0 to 1.
fn art(x: f32, y: f32, id: f32, base: f32) -> Rgb {
    let h = base + 0.34 * hash(id) - 0.10;
    let c = mix(hue(h), scale(hue(h + 0.16), 0.7), y);
    match (hash(id + 7.0) * 3.0) as u32 {
        0 => {
            let sun = ((x - 0.3 - 0.4 * hash(id + 3.0)) * 1.5).hypot(y - 0.42);
            let c = mix(c, [1.0, 0.94, 0.80], cover((sun - 0.2) * 168.0));
            let hill = 0.66 + 0.10 * (x * 7.0 + id).sin();
            mix(c, scale(hue(h + 0.3), 0.35), cover((hill - y) * 168.0))
        }
        1 => {
            let ring = ((x - 0.5) * 1.5).hypot(y - 1.05) * 7.0;
            mix(c, hue(h + 0.045 * ring.floor()), 0.85)
        }
        _ => {
            let stripe = ((x * 1.5 + y) * 4.0).rem_euclid(1.0);
            let on = cover((0.5 - stripe) * 34.0) * cover((stripe - 0.98) * 34.0);
            mix(c, hue(h + 0.14), 0.8 * on)
        }
    }
}

fn pixel(x: f32, y: f32) -> Rgb {
    let page = (x / PAGE.x()).floor();
    let x = x - page * PAGE.x();
    let look = &LOOKS[page as usize];
    let mut c = wallpaper(x, y, look);

    let (across, down) = ((x - FIRST.x()) / CELL.x(), (y - FIRST.y()) / CELL.y());
    let inside = (0.0..COLUMNS as f32).contains(&across) && (0.0..ROWS as f32).contains(&down);
    if !inside {
        return c;
    }
    let id = page * 41.0 + down.floor() * 7.0 + across.floor();
    let (x, y) = (
        across.fract() * CELL.x() - 150.0,
        down.fract() * CELL.y() - 95.0,
    );
    let half = (138.0, 88.0);
    let on = cover(rounded(x, y, half, 20.0));
    if on > 0.0 {
        let (u, v) = (x / half.0 * 0.5 + 0.5, y / half.1 * 0.5 + 0.5);
        c = mix(c, art(u, v, id, look.hue), on);
    }
    c
}

/// Fills rows on every core.
fn paint(width: usize, height: usize, row: impl Fn(usize, &mut [u8]) + Sync) -> Vec<u8> {
    let mut rgba = vec![255; width * height * 4];
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let rows = height.div_ceil(cores);
    std::thread::scope(|scope| {
        for (part, chunk) in rgba.chunks_mut(rows * width * 4).enumerate() {
            let row = &row;
            scope.spawn(move || {
                for (y, line) in chunk.chunks_mut(width * 4).enumerate() {
                    row(part * rows + y, line);
                }
            });
        }
    });
    rgba
}

/// Where the title of a card starts, on its page.
pub fn title_at(row: usize, column: usize) -> Vec2 {
    FIRST + CELL * Vec2::new(column as f32, row as f32) + Vec2::new(16.0, 192.0)
}

/// All pages as RGBA pixels.
pub fn picture() -> Vec<u8> {
    let (width, height) = (PAGE.x() as usize * PAGES, PAGE.y() as usize);
    paint(width, height, |y, line| {
        for (x, out) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let c = pixel(x as f32 + 0.5, y as f32 + 0.5);
            for (out, v) in out.iter_mut().zip(c) {
                *out = (v.clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
    })
}
