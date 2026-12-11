#!/usr/bin/env bash
# Offscreen frame times of several versions, with no window.
#   bash benchmarks/headless/run.sh [ref ...]     "worktree" is the uncommitted tree
#   RUNS=10 bash benchmarks/headless/run.sh a420c6c worktree
set -euo pipefail
repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
refs=("$@")
[ ${#refs[@]} -gt 0 ] || refs=(a420c6c b2df56d worktree)
mkdir -p "$HOME/.cache"
tmp=$(mktemp -d "$HOME/.cache/yoru-bench.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

cat > "$tmp/bench.rs" <<'RUST'
use std::time::Instant;

use crate::{
    gpu::Gpu,
    raw_elements::{NodeId, frame::Frame, layout::StackLayout, text::RawText},
    renderer::render_tree::RenderTree,
    utils::{Color, Size, Vec2},
};

fn tree() -> RenderTree {
    let mut tree = RenderTree::new();
    tree.window.physical = [1920, 1080];
    tree.window.scale = 1.0;
    tree.gpu = Some(Gpu::headless(1920, 1080));
    tree
}

fn measure(name: &str, tree: &mut RenderTree, mut step: impl FnMut(&mut RenderTree, usize)) {
    let mut all = Vec::new();
    for i in 0..360 {
        let start = Instant::now();
        step(tree, i);
        assert!(tree.draw());
        tree.gpu.as_ref().unwrap().wait();
        if i >= 60 {
            all.push(start.elapsed().as_secs_f64() * 1e6);
        }
    }
    all.sort_by(f64::total_cmp);
    println!("RESULT|{name}|{:.1}", all[150]);
}

fn rect(w: f32, h: f32, at: Vec2) -> Frame {
    Frame::new(Size::Px(w), Size::Px(h), Color::rgba(90, 120, 200, 255)).at(at)
}

fn styled(frame: Frame) -> Frame {
    frame
        .radius(6)
        .border(1.0, Color::rgb(255, 255, 255))
        .gradient(Color::rgb(40, 20, 80), 135.0)
}

fn root(tree: &mut RenderTree) -> NodeId {
    tree.ui()
        .frame(Frame::new(Size::Fill, Size::Fill, Color::rgb(10, 10, 14)))
}

fn text(content: &str) -> RawText {
    let color = Color::rgb(230, 230, 230);
    RawText::new(content.into(), Size::Px(60.0), Size::Px(18.0), 13.0, color)
}

fn grid(i: usize) -> Vec2 {
    Vec2::new((i % 100) as f32 * 19.0, (i / 100) as f32 * 10.0)
}

fn rebuild(name: &str, build: impl FnOnce(&mut RenderTree, NodeId)) {
    let mut t = tree();
    let id = root(&mut t);
    build(&mut t, id);
    measure(name, &mut t, |t, _| t.nodes.relayout(id));
}

#[test]
fn bench() {
    {
        let mut t = tree();
        let id = root(&mut t);
        t.ui().child_of(id, |ui| {
            for i in 0..10_000 {
                ui.frame(rect(16.0, 8.0, grid(i)));
            }
        });
        measure("idle frame, 10k rects", &mut t, |_, _| {});
    }
    rebuild("rebuild 10k plain rects", |t, id| {
        t.ui().child_of(id, |ui| {
            for i in 0..10_000 {
                ui.frame(rect(16.0, 8.0, grid(i)));
            }
        })
    });
    rebuild("rebuild 10k styled rects + shadow", |t, id| {
        t.ui().child_of(id, |ui| {
            for i in 0..10_000 {
                let frame = styled(rect(16.0, 8.0, grid(i)));
                ui.frame(frame.shadow(Vec2::new(0.0, 2.0), 3.0, Color::rgba(0, 0, 0, 120)));
            }
        })
    });
    rebuild("rebuild 10k two-letter texts", |t, id| {
        t.ui().child_of(id, |ui| {
            for i in 0..10_000 {
                ui.text(text("ab").at(grid(i)));
            }
        })
    });
    rebuild("16 fullscreen styled rects", |t, id| {
        t.ui().child_of(id, |ui| {
            for _ in 0..16 {
                ui.frame(styled(rect(1920.0, 1080.0, Vec2::ZERO)));
            }
        })
    });
    {
        let mut t = tree();
        let column = StackLayout::vertical(Size::Fill, Size::Fill).scrollable(true);
        let list = t.ui().stack(column, |ui| {
            for _ in 0..36_000 {
                let row = StackLayout::horizontal(Size::Fill, Size::Px(28.0));
                ui.stack(row, |ui| {
                    ui.frame(styled(rect(18.0, 18.0, Vec2::ZERO)));
                    ui.text(text("todo"));
                    ui.text(text("item"));
                    ui.frame(rect(60.0, 20.0, Vec2::ZERO).radius(6));
                    ui.frame(rect(60.0, 20.0, Vec2::ZERO).radius(6));
                });
            }
        });
        measure("scroll 216k elements", &mut t, |t, i| {
            if let Some(mut s) = t.ui().stack_mut(list) {
                s.geometry.scroll = Vec2::new(0.0, (i * 7) as f32);
            }
        });
    }
}
RUST

cat > "$tmp/patch.py" <<'PYTHON'
import shutil, sys
root, bench = sys.argv[1], sys.argv[2]

def sub(old, new):
    path = f"{root}/src/gpu/mod.rs"
    source = open(path).read()
    assert source.count(old) == 1, f"gpu/mod.rs changed, cannot patch: {old!r}"
    open(path, "w").write(source.replace(old, new))

# draw into a texture instead of a window
sub("    surface: wgpu::Surface<'static>,\n", "    surface: Option<wgpu::Surface<'static>>,\n    offscreen: Option<wgpu::TextureView>,\n")
sub("            surface,\n            device,\n            queue,\n            config,\n", "            surface: Some(surface),\n            offscreen: None,\n            device,\n            queue,\n            config,\n")
sub("        self.surface.configure(&self.device, &self.config);\n        write_screen", "        write_screen")
sub("""        let frame = match self.surface.get_current_texture() {
            Frame::Success(f) | Frame::Suboptimal(f) => f,
            Frame::Outdated | Frame::Lost => {
                self.surface.configure(&self.device, &self.config);
                return false;
            }
            _ => return false,
        };
""", "")
sub("        let view = frame.texture.create_view(&Default::default());\n", "        let view = self.offscreen.clone().unwrap();\n")
sub("        self.queue.present(frame);\n", "")
sub("    /// Reconfigures the surface", """    pub fn wait(&self) {
        self.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    }

    pub fn headless(width: u32, height: u32) -> Self {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let info = adapter.get_info();
        println!("ADAPTER {} ({:?}, {:?})", info.name, info.device_type, info.backend);
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let format = wgpu::TextureFormat::Bgra8UnormSrgb;
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode: PresentMode::AutoVsync,
            desired_maximum_frame_latency: 1,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: Vec::new(),
            color_space: Default::default(),
        };
        let screen = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        write_screen(&queue, &screen, &config, 1.0);
        let rects = RectPipeline::new(&device, format, &screen);
        let text = TextPipeline::new(&device, format, &screen);
        let images = ImagePipeline::new(&device, format, &screen);
        let transforms = TransformBuffer::new(
            &device,
            [&rects.transforms, &images.transforms, text.transforms()],
            16,
        );
        Self {
            offscreen: Some(target.create_view(&Default::default())),
            shared: Shared { instance, adapter, device: device.clone(), queue: queue.clone() },
            surface: None,
            device,
            queue,
            config,
            screen,
            scale: 1.0,
            rects,
            text,
            images,
            transforms,
            freed: Freed::default(),
            next: 0,
        }
    }

    /// Reconfigures the surface""")
shutil.copy(bench, f"{root}/src/renderer/headless_bench.rs")
open(f"{root}/src/renderer/mod.rs", "a").write("\n#[cfg(test)]\nmod headless_bench;\n")
PYTHON

export CARGO_TARGET_DIR="$tmp/target"
for i in "${!refs[@]}"; do
    ref=${refs[$i]}
    mkdir "$tmp/$i"
    if [ "$ref" = worktree ]; then
        (cd "$repo" && cp -r Cargo.toml Cargo.lock src examples tests README.md "$tmp/$i/")
    else
        git -C "$repo" archive "$ref" | tar -x -C "$tmp/$i"
    fi
    python3 -I "$tmp/patch.py" "$tmp/$i" "$tmp/bench.rs"
    echo "building $ref"
    # every copy builds to the same path, so the binary is taken before the next one
    find "$tmp/$i/src" -type f -exec touch {} +
    if ! (cd "$tmp/$i" && cargo test --offline --release --lib --no-run) > "$tmp/build.log" 2>&1; then
        cat "$tmp/build.log"
        exit 1
    fi
    cp "$(sed -n 's/.*Executable.*(\(.*\))/\1/p' "$tmp/build.log")" "$tmp/bin$i"
done

# alternating, so drift in clocks or heat hits every version alike
for run in $(seq "${RUNS:-5}"); do
    echo "run $run"
    for i in "${!refs[@]}"; do
        "$tmp/bin$i" bench --nocapture --test-threads=1 > "$tmp/out.log" 2>&1 || { cat "$tmp/out.log"; exit 1; }
        grep -oE 'RESULT.*' "$tmp/out.log" >> "$tmp/res$i"
    done
done
grep -m1 -oE 'ADAPTER.*' "$tmp/out.log"

python3 -I - "$tmp" "${refs[@]}" <<'PYTHON'
import statistics, sys
tmp, refs = sys.argv[1], sys.argv[2:]
results = []
for i in range(len(refs)):
    times = {}
    for line in open(f"{tmp}/res{i}"):
        _, name, us = line.strip().split("|")
        times.setdefault(name, []).append(float(us))
    results.append(times)
print(f"\nmedian frame in us (lowest-highest), % against {refs[0]}")
print(f"{'':34}" + "".join(f"{ref:>26}" for ref in refs))
for name in results[0]:
    base = statistics.median(results[0][name])
    row = f"{name:34}"
    for i, times in enumerate(results):
        t = times[name]
        mid = statistics.median(t)
        change = f" {100 * (mid / base - 1):+.0f}%" if i else ""
        row += f"{f'{mid:.0f} ({min(t):.0f}-{max(t):.0f}){change}':>26}"
    print(row)
PYTHON
