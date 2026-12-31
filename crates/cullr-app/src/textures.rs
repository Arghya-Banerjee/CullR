//! Background pixel conversion, paced tiled uploads, and GPU cache.

use std::{
    cell::Cell,
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
    thread::{self, JoinHandle},
};

use crossbeam_channel::{Receiver, Sender, bounded, unbounded};
use cullr_core::{ImageId, Product, ThumbBucket};
use cullr_decode::DecodedImage;
use egui::{
    Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions, pos2, vec2,
};
use parking_lot::{Condvar, Mutex};

type Key = (ImageId, Product);
const GPU_BUDGET: usize = 512 * 1024 * 1024;
const FRAME_BUDGET: usize = 24 * 1024 * 1024;
const TILE: usize = 2048;

struct Upload {
    key: Key,
    revision: u64,
    alias: u64,
    image: Arc<DecodedImage>,
}

struct Message {
    key: Key,
    revision: u64,
    alias: u64,
    texture: Texture,
}

struct Pacing {
    bytes: usize,
    stopped: bool,
}

type Pace = Arc<(Mutex<Pacing>, Condvar)>;

struct Tile {
    texture: TextureHandle,
    bounds: Rect,
}

pub(crate) struct Texture {
    tiles: Vec<Tile>,
    pub(crate) pixels: (u32, u32),
    pub(crate) dimensions: (u32, u32),
    pub(crate) final_quality: bool,
    bytes: usize,
    used: Cell<u64>,
}

impl Texture {
    pub(crate) fn paint(&self, painter: &Painter, rect: Rect, alpha: f32) {
        let pixels = vec2(self.pixels.0 as f32, self.pixels.1 as f32);
        let tint = Color32::WHITE.gamma_multiply(alpha);
        for tile in &self.tiles {
            let bounds = Rect::from_min_max(
                rect.min + (tile.bounds.min.to_vec2() / pixels) * rect.size(),
                rect.min + (tile.bounds.max.to_vec2() / pixels) * rect.size(),
            );
            painter.image(
                tile.texture.id(),
                bounds,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                tint,
            );
        }
    }

    /// Round the filmstrip preview in the GPU mesh without touching its decoded pixels.
    pub(crate) fn paint_rounded(&self, painter: &Painter, rect: Rect, alpha: f32) {
        let [tile] = self.tiles.as_slice() else {
            self.paint(painter, rect, alpha);
            return;
        };
        if !rect.is_positive() {
            return;
        }
        let radius = 4.0_f32.min(rect.width() / 2.0).min(rect.height() / 2.0);
        let color = Color32::WHITE.gamma_multiply(alpha);
        let mut mesh = egui::Mesh::with_texture(tile.texture.id());
        let mut vertex = |pos: egui::Pos2| {
            let uv = (pos - rect.min) / rect.size();
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv: pos2(uv.x, uv.y),
                color,
            });
        };
        vertex(rect.center());
        for (corner, center) in [
            rect.right_bottom() - vec2(radius, radius),
            rect.left_bottom() + vec2(radius, -radius),
            rect.left_top() + vec2(radius, radius),
            rect.right_top() + vec2(-radius, radius),
        ]
        .into_iter()
        .enumerate()
        {
            for point in 0..=4u8 {
                let angle = (corner as f32 + f32::from(point) / 4.0) * std::f32::consts::FRAC_PI_2;
                vertex(center + vec2(angle.cos(), angle.sin()) * radius);
            }
        }
        for index in 0..20 {
            mesh.add_triangle(0, index + 1, (index + 1) % 20 + 1);
        }
        painter.add(egui::Shape::mesh(mesh));
    }
}

pub(crate) struct Textures {
    input: Option<Sender<Upload>>,
    output: Receiver<Message>,
    thread: Option<JoinHandle<()>>,
    pace: Pace,
    textures: HashMap<Key, Texture>,
    waiting: VecDeque<Upload>,
    wanted: HashMap<Key, u64>,
    running: usize,
    revision: u64,
    next_alias: u64,
    frame: u64,
    pub(crate) bytes: usize,
    pub(crate) uploaded: usize,
}

impl Textures {
    pub(crate) fn new(ctx: &Context) -> Self {
        let (input, receiver) = bounded(4);
        let (output, results) = unbounded();
        let pace = Arc::new((
            Mutex::new(Pacing {
                bytes: FRAME_BUDGET,
                stopped: false,
            }),
            Condvar::new(),
        ));
        let worker_pace = pace.clone();
        let worker_ctx = ctx.clone();
        let thread = thread::Builder::new()
            .name("cullr-texprep".into())
            .spawn(move || {
                while let Ok(upload) = receiver.recv() {
                    let Upload {
                        key,
                        revision,
                        alias,
                        image,
                    } = upload;
                    let texture = prepare(&worker_ctx, &worker_pace, &image);
                    let Some(texture) = texture else { break };
                    if output
                        .send(Message {
                            key,
                            revision,
                            alias,
                            texture,
                        })
                        .is_err()
                    {
                        break;
                    }
                    worker_ctx.request_repaint();
                }
            })
            .ok();
        Self {
            input: Some(input),
            output: results,
            thread,
            pace,
            textures: HashMap::new(),
            waiting: VecDeque::new(),
            wanted: HashMap::new(),
            running: 0,
            revision: 0,
            next_alias: 0,
            frame: 0,
            bytes: 0,
            uploaded: 0,
        }
    }

    pub(crate) fn queue(&mut self, key: Key, image: Arc<DecodedImage>) {
        if self
            .textures
            .get(&key)
            .is_some_and(|texture| texture.final_quality || !image.is_final())
        {
            return;
        }
        if self.wanted.contains_key(&key) && !image.is_final() {
            return;
        }
        self.next_alias = self.next_alias.wrapping_add(1);
        let alias = self.next_alias;
        self.wanted.insert(key, alias);
        let upload = Upload {
            key,
            revision: self.revision,
            alias,
            image,
        };
        if matches!(key.1, Product::Display(_) | Product::Full) {
            self.waiting.push_front(upload);
        } else {
            self.waiting.push_back(upload);
        }
    }

    pub(crate) fn begin_frame(&mut self, ctx: &Context, pinned: &HashSet<ImageId>) {
        self.frame = self.frame.wrapping_add(1);
        self.uploaded = 0;
        for Message {
            key,
            revision,
            alias,
            texture,
        } in self.output.try_iter()
        {
            self.running = self.running.saturating_sub(1);
            if self.revision == revision && self.wanted.get(&key) == Some(&alias) {
                self.wanted.remove(&key);
                texture.used.set(self.frame);
                self.bytes += texture.bytes;
                self.uploaded += texture.bytes;
                if let Some(old) = self.textures.insert(key, texture) {
                    self.bytes -= old.bytes;
                }
            }
        }
        while self.bytes > GPU_BUDGET {
            let key = self
                .textures
                .iter()
                .filter(|((id, product), texture)| {
                    texture.used.get() + 1 < self.frame
                        && !(pinned.contains(id) && matches!(product, Product::Display(_)))
                })
                .min_by_key(|(_, texture)| texture.used.get())
                .map(|(&key, _)| key);
            if let Some(texture) = key.and_then(|key| self.textures.remove(&key)) {
                self.bytes -= texture.bytes;
            } else {
                break;
            }
        }
        self.pace.0.lock().bytes = FRAME_BUDGET;
        self.pace.1.notify_all();
        if let Some(input) = &self.input {
            while self.running < 4 {
                let Some(upload) = self.waiting.pop_front() else {
                    break;
                };
                if self.wanted.get(&upload.key) == Some(&upload.alias) {
                    if input.try_send(upload).is_err() {
                        break;
                    }
                    self.running += 1;
                }
            }
        }
        if self.thread.is_some() && (self.running != 0 || !self.waiting.is_empty()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    pub(crate) fn get(&self, id: ImageId, product: Product) -> Option<&Texture> {
        let texture = self.textures.get(&(id, product))?;
        texture.used.set(self.frame);
        Some(texture)
    }

    pub(crate) fn thumb(&self, id: ImageId) -> Option<&Texture> {
        [ThumbBucket::L1024, ThumbBucket::M512, ThumbBucket::S256]
            .into_iter()
            .find_map(|bucket| self.get(id, Product::Thumb(bucket)))
    }

    pub(crate) fn invalidate(&mut self, id: ImageId) {
        self.textures.retain(|(item, _), texture| {
            if *item == id {
                self.bytes -= texture.bytes;
                false
            } else {
                true
            }
        });
        self.wanted.retain(|(item, _), _| *item != id);
        self.waiting.retain(|upload| upload.key.0 != id);
    }

    pub(crate) fn clear(&mut self) {
        self.textures.clear();
        self.wanted.clear();
        self.waiting.clear();
        self.bytes = 0;
        self.revision = self.revision.wrapping_add(1);
    }
}

impl Drop for Textures {
    fn drop(&mut self) {
        self.pace.0.lock().stopped = true;
        self.pace.1.notify_all();
        drop(self.input.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn prepare(ctx: &Context, pace: &Pace, image: &DecodedImage) -> Option<Texture> {
    let (width, height) = (image.width as usize, image.height as usize);
    if width.checked_mul(height)?.checked_mul(4)? != image.pixels.len() {
        return None;
    }
    let mut tiles = Vec::new();
    for y in (0..height).step_by(TILE) {
        for x in (0..width).step_by(TILE) {
            let (w, h) = (TILE.min(width - x), TILE.min(height - y));
            let bytes = w * h * 4;
            let mut budget = pace.0.lock();
            while budget.bytes < bytes && !budget.stopped {
                ctx.request_repaint();
                pace.1.wait(&mut budget);
            }
            if budget.stopped {
                return None;
            }
            budget.bytes -= bytes;
            drop(budget);

            let mut slab = Vec::with_capacity(bytes);
            for row in y..y + h {
                let start = (row * width + x) * 4;
                slab.extend_from_slice(&image.pixels[start..start + w * 4]);
            }
            let tile = ctx.load_texture(
                "Cullr photo",
                ColorImage::from_rgba_premultiplied([w, h], &slab),
                TextureOptions::LINEAR,
            );
            let bounds = Rect::from_min_size(pos2(x as f32, y as f32), vec2(w as f32, h as f32));
            tiles.push(Tile {
                texture: tile,
                bounds,
            });
        }
    }
    Some(Texture {
        tiles,
        pixels: (image.width, image.height),
        dimensions: image.source_dims,
        final_quality: image.is_final(),
        bytes: image.pixels.len(),
        used: Cell::new(0),
    })
}
