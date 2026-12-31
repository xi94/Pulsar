//! Draws the same scenes with every renderer and compares the pictures.
//!
//! Each renderer has shaders of its own, so a change to one of them is easily forgotten in the
//! others. Vulkan's are the ones that macOS and Linux draw with.

use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::windows::EventLoopBuilderExtWindows;
use winit::window::WindowId;

use crate::graphics::{
    BackgroundStyle, DrawList, Gradient, ImageData, Lens, Texture, TextureHost, TextureId, UvRect,
};
use crate::platform::{Window, WindowOptions};
use crate::render::{Backdrop, Frame, FrameSize, GraphicsApi, Renderer, SurfaceId, SurfaceTarget};
use crate::weather::{Weather, WeatherField, WeatherKind};
use crate::{Choice, Color, CornerRadii, Rect, Vec2};

/// The size of every scene in logical pixels.
const SCENE: Vec2 = Vec2::new(320.0, 240.0);

/// The display scales that are compared. The second one puts edges between pixels.
const SCALES: [f32; 2] = [1.0, 1.25];

/// The colour behind everything.
const BACKGROUND: Color = Color::rgb(24, 26, 38);

/// Renderers round a little differently. The faintest pattern is stronger than this.
const ROUNDING: u8 = 2;

/// The share of pixels that may differ. Every renderer smooths edges a little differently, but they
/// are only a small part of a picture.
const MAX_DIFFERENT: f32 = 0.01;

/// The number of pixels that may have a colour the other picture has nowhere near. That only happens
/// where edges meet, and even the smallest pattern covers far more pixels.
const MAX_STRAYS: usize = 20;

struct Scene {
    name: String,
    list: DrawList,
    backdrop: Backdrop,
    weather: Option<WeatherKind>,
}

impl Scene {
    fn new(name: impl Into<String>, scale: f32, draw: impl FnOnce(&mut DrawList)) -> Self {
        let mut list = DrawList::default();
        list.set_pixel_scale(scale);
        draw(&mut list);
        list.finish();

        Self {
            name: name.into(),
            list,
            backdrop: Backdrop::default(),
            weather: None,
        }
    }
}

/// The images that scenes draw.
#[derive(Debug, Clone, Copy)]
struct Images {
    photo: Texture,

    /// An image that is gone by the time it is drawn.
    removed: TextureId,
}

impl Images {
    fn upload(renderer: &mut Renderer) -> Self {
        const SIDE: u32 = 64;

        let pixels = (0..SIDE * SIDE)
            .flat_map(|index| {
                let (x, y) = (index % SIDE, index / SIDE);
                let is_light = (x / 8 + y / 8).is_multiple_of(2);

                [(x * 4) as u8, (y * 4) as u8, u8::from(is_light) * 255, 255]
            })
            .collect();

        let image = ImageData::new(SIDE, SIDE, pixels).with_mipmaps();
        let photo = renderer.create_texture(&image).expect("room for an image");

        let removed = renderer
            .create_texture(&ImageData::transparent(4, 4))
            .expect("room for an image");

        renderer.destroy_texture(removed.id);

        Self {
            photo,
            removed: removed.id,
        }
    }
}

fn scenes(images: Images, scale: f32) -> Vec<Scene> {
    let mut scenes = vec![
        Scene::new("shapes", scale, draw_shapes),
        Scene::new("images", scale, |list| draw_images(list, images)),
        Scene::new("glass", scale, |list| draw_glass(list, images)),
        Scene::new("liquid glass", scale, |list| {
            draw_liquid_glass(list, images);
        }),
    ];

    scenes.extend(BackgroundStyle::ALL.iter().map(|&style| Scene {
        backdrop: Backdrop {
            style,
            intensity: 1.0,
            size: 1.0,
            light: 0.7,
            grain: 0.0,
        },
        ..Scene::new(format!("the pattern {style:?}"), scale, |list| {
            draw_patterns(list, style);
        })
    }));

    scenes.push(Scene {
        backdrop: Backdrop {
            grain: 1.0,
            ..Backdrop::default()
        },
        ..Scene::new("film grain", scale, draw_background)
    });

    scenes.extend([WeatherKind::Snow, WeatherKind::Rain].map(|kind| Scene {
        weather: Some(kind),
        ..Scene::new(format!("{kind:?}"), scale, |list| {
            draw_background(list);
            draw_glass(list, images);
        })
    }));

    scenes
}

fn draw_background(list: &mut DrawList) {
    let whole = Rect::new(0.0, 0.0, SCENE.x, SCENE.y);
    let color = Gradient::vertical(BACKGROUND, Color::rgb(52, 38, 70));

    list.add_backdrop(whole, color, 1.0);
}

fn draw_shapes(list: &mut DrawList) {
    let corners = CornerRadii::new(4.0, 12.0, 20.0, 0.0);
    let card = Rect::new(20.0, 20.0, 120.0, 80.0);

    // On a dark background, only a bright shadow shows how it fades.
    list.add_shadow(card, 12.0, 18.0, Color::rgb(255, 210, 120));
    list.add_rounded_rect(card, corners, Color::rgb(70, 90, 200));
    list.add_rounded_outline(card, corners, 1.0, Color::rgba(255, 255, 255, 120));

    let faded = Gradient {
        top_left: Color::rgb(255, 80, 60),
        top_right: Color::rgba(40, 200, 120, 200),
        bottom_left: Color::rgba(250, 220, 40, 90),
        bottom_right: Color::TRANSPARENT,
    };

    list.add_rounded_gradient(Rect::new(160.0, 20.0, 140.0, 80.0), corners, faded);

    list.add_circle(Vec2::new(50.0, 150.0), 24.0, Color::rgb(240, 240, 250));
    list.add_ring(Vec2::new(110.5, 150.5), 20.0, 3.0, Color::rgb(90, 220, 220));

    let from = Vec2::new(20.0, 190.0);
    list.add_line(
        from,
        Vec2::new(140.0, 228.0),
        2.0,
        Color::rgb(250, 140, 200),
    );

    list.clipped(Rect::new(160.0, 110.0, 60.0, 110.0), |list| {
        let square = Rect::new(150.0, 120.0, 120.0, 90.0);
        list.add_color_picker_square(square, CornerRadii::all(8.0), 210.0, 255);
    });

    // Nothing of this is inside of the window.
    list.clipped(Rect::new(400.0, 300.0, 50.0, 50.0), |list| {
        list.add_rect(Rect::new(0.0, 0.0, 500.0, 500.0), Color::WHITE);
    });
}

fn draw_images(list: &mut DrawList, images: Images) {
    let photo = images.photo.id;
    let corners = CornerRadii::all(10.0);

    let large = Rect::new(10.0, 10.0, 150.0, 150.0);
    list.add_image(large, photo, Color::WHITE, corners, UvRect::FULL);

    // This small, it is drawn from one of the smaller copies.
    let small = Rect::new(180.0, 10.0, 13.0, 13.0);
    list.add_image(small, photo, Color::WHITE, corners, UvRect::FULL);

    let turned = Rect::new(210.0, 30.0, 70.0, 70.0);
    let tint = Color::rgba(255, 180, 120, 200);
    list.add_rotated_image(turned, 0.6, photo, tint, UvRect::FULL);

    let gone = Rect::new(180.0, 130.0, 100.0, 80.0);
    list.add_image(gone, images.removed, Color::WHITE, corners, UvRect::FULL);
}

/// Shows a pattern as the window's background, covered, small and as a sample.
fn draw_patterns(list: &mut DrawList, style: BackgroundStyle) {
    let corners = CornerRadii::all(8.0);

    draw_background(list);

    list.add_plain_backdrop(
        Rect::new(0.0, 180.0, SCENE.x, 60.0),
        CornerRadii::SQUARE,
        Gradient::flat(BACKGROUND),
        Vec2::ZERO,
        1.0,
    );

    let miniature = Rect::new(200.0, 20.0, 100.0, 70.0);
    list.add_backdrop_miniature(miniature, corners, BACKGROUND, 0.5, 1.0);

    let sample = Rect::new(200.0, 110.0, 100.0, 60.0);
    list.add_pattern_swatch(sample, corners, BACKGROUND, style, 0.8);
}

/// Draws glass that shares a blur, glass with one of its own, and glass that reaches out of the
/// window.
fn draw_glass(list: &mut DrawList, images: Images) {
    let corners = CornerRadii::all(12.0);

    let photo = Rect::new(60.0, 40.0, 200.0, 160.0);
    list.add_image(photo, images.photo.id, Color::WHITE, corners, UvRect::FULL);

    list.add_blurred_backdrop(Rect::new(20.0, 60.0, 100.0, 50.0), corners, 9.0, 255);
    list.add_blurred_backdrop(Rect::new(200.0, 60.0, 90.0, 50.0), corners, 9.0, 200);
    list.add_blurred_backdrop(Rect::new(130.0, 90.0, 60.0, 60.0), corners, 3.0, 255);

    let label = Rect::new(150.0, 110.0, 40.0, 60.0);
    list.add_rounded_rect(label, corners, Color::rgb(250, 90, 90));

    list.add_blurred_backdrop(Rect::new(-30.0, 170.0, 400.0, 110.0), corners, 18.0, 255);
}

/// Draws liquid glass for light and for dark text, as small as a button, with corners that all differ
/// and with the light on its edge.
fn draw_liquid_glass(list: &mut DrawList, images: Images) {
    let photo = Rect::new(40.0, 20.0, 240.0, 200.0);
    list.add_image(
        photo,
        images.photo.id,
        Color::WHITE,
        CornerRadii::SQUARE,
        UvRect::FULL,
    );

    let darkening = Lens {
        spread: 1.5,
        depth: 26.0,
        tone: 0.65,
    };

    let lightening = Lens {
        tone: -0.8,
        ..darkening
    };

    let corners = CornerRadii::new(0.0, 6.0, 14.0, 30.0);
    list.add_liquid_glass(Rect::new(20.0, 30.0, 130.0, 110.0), corners, darkening, 255);
    list.add_liquid_glass(
        Rect::new(170.0, 30.0, 130.0, 110.0),
        corners,
        lightening,
        220,
    );

    let button = Rect::new(60.0, 160.0, 110.0, 32.0);
    list.add_liquid_glass(button, CornerRadii::all(6.0), darkening, 255);
    list.add_shaded_outline(button, CornerRadii::all(6.0), 1.2, |place| {
        Color::rgba(255, 255, 255, (place.x * 200.0) as u8)
    });
}

/// A finished frame.
struct Picture {
    pixels: Vec<[u8; 4]>,
    width: usize,
}

impl Picture {
    /// The pixels that have another colour in `other`.
    fn different(&self, other: &Self) -> Vec<usize> {
        let is_different = |&index: &usize| {
            let mut channels = self.pixels[index].iter().zip(other.pixels[index]);
            channels.any(|(value, other)| value.abs_diff(other) > ROUNDING)
        };

        (0..self.pixels.len()).filter(is_different).collect()
    }

    /// Whether `other` has the colour of a pixel neither there nor right next to it.
    fn is_stray(&self, index: usize, other: &Self) -> bool {
        let ranges = other.colors_around(index % self.width, index / self.width);

        self.pixels[index]
            .iter()
            .zip(ranges)
            .any(|(&value, [low, high])| {
                value < low.saturating_sub(ROUNDING) || value > high.saturating_add(ROUNDING)
            })
    }

    /// The lowest and the highest value of every channel in a pixel and its neighbours.
    fn colors_around(&self, x: usize, y: usize) -> [[u8; 2]; 4] {
        let height = self.pixels.len() / self.width;
        let mut ranges = [[u8::MAX, u8::MIN]; 4];

        for y in y.saturating_sub(1)..(y + 2).min(height) {
            for x in x.saturating_sub(1)..(x + 2).min(self.width) {
                for ([low, high], value) in ranges.iter_mut().zip(self.pixels[y * self.width + x]) {
                    *low = value.min(*low);
                    *high = value.max(*high);
                }
            }
        }

        ranges
    }

    fn is_blank(&self) -> bool {
        self.pixels.iter().all(|&pixel| pixel == self.pixels[0])
    }
}

/// Everything that one renderer drew.
struct Drawing {
    api: GraphicsApi,
    pictures: Vec<(String, Picture)>,
}

impl Drawing {
    /// Draws every scene with `api`, or returns `None` if that does not start on this computer.
    fn of(api: GraphicsApi, event_loop: &ActiveEventLoop) -> Option<Self> {
        let options = WindowOptions {
            size: SCENE,
            min_size: SCENE,
            ..WindowOptions::default()
        };

        let window = Window::create(event_loop, &options).expect("a hidden window");
        let target = SurfaceTarget {
            window: window.handle(),
            size: size_at(SCALES[0]),
            is_transparent: false,
        };

        // Another one takes over when this one does not start.
        let mut renderer = Renderer::new(target, api).ok()?;
        if renderer.api() != api {
            return None;
        }

        let images = Images::upload(&mut renderer);
        let mut pictures = Vec::new();

        for scale in SCALES {
            let size = size_at(scale);
            renderer.resize(SurfaceId::MAIN, size);

            for scene in scenes(images, scale) {
                draw(&mut renderer, &scene);

                let picture = Picture {
                    pixels: renderer.picture(SurfaceId::MAIN).expect("a picture"),
                    width: size.physical_width as usize,
                };

                pictures.push((format!("{} at {scale}", scene.name), picture));
            }
        }

        Some(Self { api, pictures })
    }

    /// The scenes that look different in the pictures of another renderer.
    fn differences(&self, other: &Self) -> Vec<String> {
        let mut differences = Vec::new();

        for ((scene, picture), (_, expected)) in self.pictures.iter().zip(&other.pictures) {
            let different = picture.different(expected);
            let strays: Vec<_> = different
                .iter()
                .copied()
                .filter(|&index| {
                    picture.is_stray(index, expected) || expected.is_stray(index, picture)
                })
                .collect();

            let share = different.len() as f32 / picture.pixels.len() as f32;
            if share <= MAX_DIFFERENT && strays.len() <= MAX_STRAYS {
                continue;
            }

            let first = *strays.first().unwrap_or(&different[0]);

            differences.push(format!(
                "{} and {} draw {scene} differently in {} places, such as ({}, {}): {:?}, {:?}",
                self.api.name(),
                other.api.name(),
                different.len(),
                first % picture.width,
                first / picture.width,
                picture.pixels[first],
                expected.pixels[first],
            ));
        }

        differences
    }

    fn blank_pictures(&self) -> Vec<String> {
        self.pictures
            .iter()
            .filter(|(_, picture)| picture.is_blank())
            .map(|(scene, _)| format!("{} leaves {scene} blank", self.api.name()))
            .collect()
    }
}

fn draw(renderer: &mut Renderer, scene: &Scene) {
    let field = scene.weather.map(weather_of);
    let weather = field.as_ref().and_then(WeatherField::particles);

    let frame = Frame {
        draw_list: &scene.list,
        clear_color: BACKGROUND,
        backdrop: scene.backdrop,
        weather: weather.map(|(kind, particles)| (kind, &particles[..1])),
        only_weather_moved: false,
    };

    renderer.render(SurfaceId::MAIN, &frame).expect("a frame");

    // The rest of the weather comes with a frame that leaves everything else as it is.
    if weather.is_some() {
        let frame = Frame {
            weather,
            only_weather_moved: true,
            ..frame
        };

        renderer.render(SurfaceId::MAIN, &frame).expect("a frame");
    }
}

fn size_at(scale: f32) -> FrameSize {
    FrameSize {
        physical_width: (SCENE.x * scale) as u32,
        physical_height: (SCENE.y * scale) as u32,
        logical_width: SCENE.x,
        logical_height: SCENE.y,
    }
}

/// Weather that has been falling for a while.
fn weather_of(kind: WeatherKind) -> WeatherField {
    const FRAMES: u32 = 100;

    let start = Instant::now();
    let mut field = WeatherField::default();

    for frame in 0..FRAMES {
        let now = start + Duration::from_millis(16) * frame;
        field.advance(Some(Weather::new(kind)), SCENE, BACKGROUND, now);
    }

    field
}

/// Compares the renderers as soon as the system lets windows be made, and stops.
#[derive(Default)]
struct Comparison {
    problems: Vec<String>,
}

impl ApplicationHandler for Comparison {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let drawings: Vec<_> = GraphicsApi::ALL
            .iter()
            .filter_map(|&api| Drawing::of(api, event_loop))
            .collect();

        for (index, drawing) in drawings.iter().enumerate() {
            self.problems.extend(drawing.blank_pictures());

            for other in &drawings[index + 1..] {
                self.problems.extend(drawing.differences(other));
            }
        }

        event_loop.exit();
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

/// Only compares the renderers that start on this computer.
#[test]
fn every_renderer_draws_the_same_pictures() {
    let event_loop = EventLoop::builder()
        .with_any_thread(true)
        .build()
        .expect("an event loop");

    let mut comparison = Comparison::default();
    event_loop.run_app(&mut comparison).expect("a comparison");

    let problems = comparison.problems;
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
