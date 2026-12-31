//! The arithmetic behind a frame, kept free of GPU types so it can be unit tested.
//!
//! Everything here is a pure function of the frame size and the draw commands: how logical pixels
//! map to physical ones, where scissor rectangles land, how deep into the blur chain each piece of
//! glass samples, and the byte layout of the uniform data the shaders read.

use bytemuck::{Pod, Zeroable};

use crate::Rect;
use crate::graphics::draw_list::{DrawCommand, DrawList, RoundedBoxParams, ShaderKind};
use crate::graphics::{BackgroundStyle, TextureId};

/// The number of half-size levels in the blur chain. Level 0 is half the frame, level 3 a
/// sixteenth.
pub(crate) const BLUR_LEVEL_COUNT: u32 = 4;

/// The size of the surface a frame renders into.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FrameSize {
    pub physical_width: u32,
    pub physical_height: u32,
    pub logical_width: f32,
    pub logical_height: f32,
}

impl FrameSize {
    pub(crate) fn pixel_scale(self) -> f32 {
        if self.logical_width > 0.0 {
            self.physical_width as f32 / self.logical_width
        } else {
            1.0
        }
    }

    /// Whether there is anything to draw into.
    pub(crate) fn is_empty(self) -> bool {
        self.physical_width == 0 || self.physical_height == 0
    }
}

/// The user's window background settings, read by the backdrop shader.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Backdrop {
    /// The pattern drawn over the background colour.
    pub style: BackgroundStyle,

    /// The strength of the pattern, from 0 to 1.
    pub intensity: f32,

    /// The scale of the pattern, 1 being its designed size.
    pub size: f32,

    /// The strength of the soft light from the top of the window, from 0 to 1.
    pub light: f32,

    /// The strength of the film grain, from 0 to 1.
    pub grain: f32,
}

impl Default for Backdrop {
    /// No pattern, with the soft top light and film grain at half strength.
    fn default() -> Self {
        Self {
            style: BackgroundStyle::None,
            intensity: 0.5,
            size: 1.0,
            light: 0.5,
            grain: 0.5,
        }
    }
}

/// A part of an image in pixels, which drawing is limited to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scissor {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl Scissor {
    /// All of a frame.
    pub(crate) fn whole(size: FrameSize) -> Self {
        Self {
            x: 0,
            y: 0,
            width: size.physical_width,
            height: size.physical_height,
        }
    }

    /// The part of a frame inside of `clip`, or all of it without one.
    fn inside(clip: Option<Rect>, size: FrameSize) -> Self {
        let Some(clip) = clip else {
            return Self::whole(size);
        };

        let scale = size.pixel_scale();
        let to_pixels =
            |value: f32, limit: u32| ((value * scale) as i64).clamp(0, i64::from(limit)) as u32;

        let left = to_pixels(clip.x, size.physical_width);
        let top = to_pixels(clip.y, size.physical_height);
        let right = to_pixels(clip.right(), size.physical_width).max(left);
        let bottom = to_pixels(clip.bottom(), size.physical_height).max(top);

        Self {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        }
    }

    fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// Every pixel that `area` touches in an image of `width` by `height` pixels.
    fn around(area: Rect, (width, height): (u32, u32)) -> Self {
        let x = (area.x.floor() as u32).min(width);
        let y = (area.y.floor() as u32).min(height);

        Self {
            x,
            y,
            width: (area.right().ceil() as u32).min(width) - x,
            height: (area.bottom().ceil() as u32).min(height) - y,
        }
    }
}

/// The size in pixels of blur level `level` for a frame of `size`.
pub(crate) fn blur_level_size(size: FrameSize, level: u32) -> (u32, u32) {
    (
        blur_level_extent(size.physical_width, level),
        blur_level_extent(size.physical_height, level),
    )
}

/// The size of blur level `level` along one axis of a frame `frame_extent` pixels long.
fn blur_level_extent(frame_extent: u32, level: u32) -> u32 {
    let divisor = 2_u32 << level;
    frame_extent.div_ceil(divisor).max(1)
}

/// The blur of one piece of glass: the level of the chain it reads, and the number of passes there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct BlurPlan {
    level: u32,
    iterations: u32,

    /// Distance between blur taps, in texels of the level.
    step: f32,
}

/// Plans the blur for a Gaussian of sigma `spread` logical pixels.
///
/// Glass blurs at the level where its spread is one or two texels wide, so a pass or two covers it,
/// and reads that level back through a cubic filter that hides the texels. Halving and the cubic
/// filter already spread the image a little, so the passes only add the rest of the variance.
fn blur_plan(size: FrameSize, spread: f32) -> BlurPlan {
    const LEVEL_SPREAD: f32 = 1.5;
    const KERNEL_SPREAD: f32 = 1.95;
    const MAX_STEP: f32 = 1.25;
    const FILTER_VARIANCE: f32 = 0.58;
    const MAX_ITERATIONS: u32 = 6;

    let spread = spread * size.pixel_scale();
    let halvings = (spread / LEVEL_SPREAD).max(2.0).log2() as u32;
    let level = halvings.min(BLUR_LEVEL_COUNT) - 1;
    let level_spread = spread / (2_u32 << level) as f32;
    let variance = (level_spread * level_spread - FILTER_VARIANCE).max(0.0);
    let pass_spread = KERNEL_SPREAD * MAX_STEP;
    let iterations = ((variance / (pass_spread * pass_spread)).ceil() as u32).min(MAX_ITERATIONS);
    let step = if iterations > 0 {
        (variance / iterations as f32).sqrt() / KERNEL_SPREAD
    } else {
        0.0
    };

    BlurPlan {
        level,
        iterations,
        step,
    }
}

/// An image that a blur reads or draws into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlurImage {
    /// Everything drawn so far, in full size.
    Frame,

    /// One of the two images of a level. The blur bounces between them and ends in the first.
    Level { level: u32, copy: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlurShader {
    /// Shrinks an image to half its size.
    Halve,

    /// Blurs along one direction.
    Blur,
}

/// One pass of a blur, from one image to another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BlurPass {
    pub(crate) shader: BlurShader,
    pub(crate) source: BlurImage,
    pub(crate) target: BlurImage,
    pub(crate) effect: EffectUniform,

    /// The pixels of the target that are needed. The others can hold anything.
    pub(crate) scissor: Scissor,
}

impl BlurPlan {
    /// The image that holds the finished blur.
    fn result(self) -> BlurImage {
        BlurImage::Level {
            level: self.level,
            copy: 0,
        }
    }

    /// The distance from which the blur picks up colours for a pixel, in pixels of the frame.
    fn reach(self) -> f32 {
        /// The outermost sample that the blur shader takes, in steps.
        const OUTERMOST_SAMPLE: f32 = 5.18;

        /// The extra reach of downsampling and smoothing, in texels of the level.
        const FILTER_REACH: f32 = 6.0;

        let pass_reach = OUTERMOST_SAMPLE * self.step + 1.0;
        let texels = FILTER_REACH + pass_reach * self.iterations as f32;

        texels * (2_u32 << self.level) as f32
    }
}

/// A blur of the part of a frame that lies behind glass.
///
/// Most glass is as small as a button, so leaving out the rest of the frame saves nearly all of the
/// work, and it looks the same.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Blur {
    plan: BlurPlan,

    /// The part of the frame visible through the glass, in pixels.
    area: Rect,
}

impl Blur {
    /// The blur behind glass that covers `glass`, or `None` if all of it is outside of the frame.
    fn behind(glass: Rect, plan: BlurPlan, size: FrameSize) -> Option<Self> {
        let scale = size.pixel_scale();
        let frame = Rect::new(
            0.0,
            0.0,
            size.physical_width as f32,
            size.physical_height as f32,
        );

        let area = Rect::new(
            glass.x * scale,
            glass.y * scale,
            glass.w * scale,
            glass.h * scale,
        )
        .outset(plan.reach())
        .intersect(frame);

        (!area.is_empty()).then_some(Self { plan, area })
    }

    /// The part of the frame that the blur starts from.
    #[cfg(windows)]
    pub(crate) fn frame_scissor(self, size: FrameSize) -> Scissor {
        Scissor::around(self.area, (size.physical_width, size.physical_height))
    }

    /// The same part in the images of `level`.
    fn scissor(self, level: u32, size: FrameSize) -> Scissor {
        let (width, height) = blur_level_size(size, level);
        let across = width as f32 / size.physical_width as f32;
        let down = height as f32 / size.physical_height as f32;

        let area = Rect::new(
            self.area.x * across,
            self.area.y * down,
            self.area.w * across,
            self.area.h * down,
        );

        Scissor::around(area, (width, height))
    }

    /// The passes that blur a frame of `size`, in order: down to the plan's level, then sideways
    /// and down over and over.
    pub(crate) fn passes(self, size: FrameSize) -> impl Iterator<Item = BlurPass> {
        let plan = self.plan;

        let halvings = (0..=plan.level).map(move |level| {
            let (source, (width, height)) = match level.checked_sub(1) {
                Some(above) => (
                    BlurImage::Level {
                        level: above,
                        copy: 0,
                    },
                    blur_level_size(size, above),
                ),
                None => (
                    BlurImage::Frame,
                    (size.physical_width, size.physical_height),
                ),
            };

            BlurPass {
                shader: BlurShader::Halve,
                source,
                target: BlurImage::Level { level, copy: 0 },
                effect: EffectUniform::blur_pass([1.0 / width as f32, 1.0 / height as f32]),
                scissor: self.scissor(level, size),
            }
        });

        let (width, height) = blur_level_size(size, plan.level);
        let scissor = self.scissor(plan.level, size);
        let scratch = BlurImage::Level {
            level: plan.level,
            copy: 1,
        };

        let sideways = BlurPass {
            shader: BlurShader::Blur,
            source: plan.result(),
            target: scratch,
            effect: EffectUniform::blur_pass([plan.step / width as f32, 0.0]),
            scissor,
        };

        let down = BlurPass {
            shader: BlurShader::Blur,
            source: scratch,
            target: plan.result(),
            effect: EffectUniform::blur_pass([0.0, plan.step / height as f32]),
            scissor,
        };

        halvings.chain((0..plan.iterations).flat_map(move |_| [sideways, down]))
    }
}

/// An image that the shader of a [`Draw`] reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Picture {
    /// The shader reads none.
    None,

    /// An image of the application. It may be gone already, and then there is nothing to draw.
    Texture(TextureId),

    /// What is behind a piece of glass, blurred.
    Blurred(BlurImage),
}

/// A part of the frame's geometry, with everything that its shader needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Draw {
    pub(crate) shader: ShaderKind,
    pub(crate) picture: Picture,

    /// The values for the shader, if it takes any.
    pub(crate) effect: Option<EffectUniform>,

    pub(crate) scissor: Scissor,
    pub(crate) first_index: u32,
    pub(crate) index_count: u32,
}

impl Draw {
    /// What `command` draws into a frame of `size`, or `None` if nothing of it can be seen.
    fn of(command: &DrawCommand, size: FrameSize, backdrop: Backdrop) -> Option<Self> {
        let params = command.rounded_box;

        let (picture, effect) = match command.shader {
            ShaderKind::Solid | ShaderKind::ColorPicker => (Picture::None, None),
            ShaderKind::Textured => (Picture::Texture(command.texture?), None),
            ShaderKind::Shadow => (Picture::None, Some(EffectUniform::shadow(params))),
            ShaderKind::Backdrop => {
                let effect = EffectUniform::backdrop(size, backdrop, params);
                (Picture::None, Some(effect))
            }
            ShaderKind::BackdropBlur => {
                let plan = blur_plan(size, params.edge_width);
                let effect = EffectUniform::glass(size, plan);
                (Picture::Blurred(plan.result()), Some(effect))
            }
            ShaderKind::LiquidGlass => {
                let plan = blur_plan(size, params.edge_width);
                let effect = EffectUniform::liquid_glass(size, plan, params);
                (Picture::Blurred(plan.result()), Some(effect))
            }
        };

        let scissor = Scissor::inside(command.clip, size);

        (!scissor.is_empty()).then_some(Self {
            shader: command.shader,
            picture,
            effect,
            scissor,
            first_index: command.index_offset,
            index_count: command.index_count,
        })
    }
}

/// One thing that a frame draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Step {
    Draw(Draw),

    /// Blur what is drawn so far, for the glass that follows.
    Blur(Blur),

    /// Draw the weather in front of the window's background, if there is any.
    Weather,
}

/// Everything that a frame of `size` draws, in order.
///
/// Glass shows what is drawn before it. Pieces that follow each other directly and blur alike share
/// one blur.
pub(crate) fn steps(
    list: &DrawList,
    size: FrameSize,
    backdrop: Backdrop,
) -> impl Iterator<Item = Step> {
    let commands = list.commands();
    let below_weather = below_weather(commands);
    let mut last_plan = None;

    commands
        .iter()
        .enumerate()
        .flat_map(move |(index, command)| {
            let plan = glass_plan(command, size);
            let blur = plan
                .filter(|_| plan != last_plan)
                .and_then(|plan| blur_behind_run(list, &commands[index..], plan, size))
                .map(Step::Blur);

            last_plan = plan;

            let draw = Draw::of(command, size, backdrop).map(Step::Draw);
            let weather = (below_weather == Some(index)).then_some(Step::Weather);

            blur.into_iter().chain(draw).chain(weather)
        })
}

/// The blur of `command`, if it is a piece of glass.
fn glass_plan(command: &DrawCommand, size: FrameSize) -> Option<BlurPlan> {
    let is_glass = matches!(
        command.shader,
        ShaderKind::BackdropBlur | ShaderKind::LiquidGlass
    );

    is_glass.then(|| blur_plan(size, command.rounded_box.edge_width))
}

/// The blur behind all the glass that `commands` start with, as long as it blurs like `plan`.
fn blur_behind_run(
    list: &DrawList,
    commands: &[DrawCommand],
    plan: BlurPlan,
    size: FrameSize,
) -> Option<Blur> {
    let glass = commands
        .iter()
        .take_while(|command| glass_plan(command, size) == Some(plan))
        .filter_map(|command| list.command_bounds(command))
        .reduce(Rect::union)?;

    Blur::behind(glass, plan, size)
}

/// The command that the weather goes on top of, if there is any background to fall in front of.
///
/// The window's background is always drawn first. What covers its pattern comes right after it, and
/// later commands with the same shader are only samples of patterns.
fn below_weather(commands: &[DrawCommand]) -> Option<usize> {
    let is_background = |command: &DrawCommand| command.shader == ShaderKind::Backdrop;
    let covers_pattern =
        |command: &&DrawCommand| is_background(command) && command.rounded_box.pattern_shown <= 0.0;

    let (first, rest) = commands.split_first()?;
    is_background(first).then(|| rest.iter().take_while(covers_pattern).count())
}

/// The first uniform block: the logical size vertices are expressed in.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct ViewportUniform {
    size: [f32; 2],
    padding: [f32; 2],
}

impl ViewportUniform {
    pub(crate) fn of(size: FrameSize) -> Self {
        Self {
            size: [size.logical_width, size.logical_height],
            padding: [0.0; 2],
        }
    }
}

/// The second uniform block: three vectors whose meaning depends on the shader reading them.
///
/// - Shadow: `a = (quad width, quad height, corner radius, blur)`, `b = (line width, 0, 0, 0)`.
/// - Backdrop: `a = (target width, target height, intensity, style)`, `b = (pattern scale, light,
///   grain, shrink)`.
/// - Glass and blur passes: `a = (target width, target height, step x, step y)`.
/// - Liquid glass: `a` as above, `b = (width, height, depth, tone)`, `c` = the corner radii,
///   clockwise from the top left. Its lengths are in physical pixels, and `d.x` is how many of them
///   make a logical one.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct EffectUniform {
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    d: [f32; 4],
}

impl EffectUniform {
    fn shadow(params: RoundedBoxParams) -> Self {
        Self {
            a: [
                params.quad_width,
                params.quad_height,
                params.corner_radius,
                params.edge_width,
            ],
            b: [params.line_width, 0.0, 0.0, 0.0],
            ..Self::default()
        }
    }

    fn backdrop(size: FrameSize, backdrop: Backdrop, params: RoundedBoxParams) -> Self {
        let pattern_size = if params.is_swatch { 1.0 } else { backdrop.size };

        Self {
            a: [
                size.physical_width as f32,
                size.physical_height as f32,
                backdrop.intensity * params.pattern_shown,
                backdrop.style.shader_index() as f32,
            ],
            b: [
                size.pixel_scale() * pattern_size,
                backdrop.light,
                backdrop.grain,
                params.backdrop_scale,
            ],
            ..Self::default()
        }
    }

    fn glass(size: FrameSize, plan: BlurPlan) -> Self {
        let (width, height) = blur_level_size(size, plan.level);

        Self {
            a: [
                size.physical_width as f32,
                size.physical_height as f32,
                1.0 / width as f32,
                1.0 / height as f32,
            ],
            ..Self::default()
        }
    }

    fn liquid_glass(size: FrameSize, plan: BlurPlan, params: RoundedBoxParams) -> Self {
        let scale = size.pixel_scale();
        let lens = params.lens;

        Self {
            b: [
                params.quad_width * scale,
                params.quad_height * scale,
                lens.depth * scale,
                lens.tone,
            ],
            c: lens.radii.map(|radius| radius * scale),
            d: [scale, 0.0, 0.0, 0.0],
            ..Self::glass(size, plan)
        }
    }

    /// A pass that takes its samples this far apart, as a share of the image it reads.
    fn blur_pass([across, down]: [f32; 2]) -> Self {
        Self {
            a: [0.0, 0.0, across, down],
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::{Gradient, Lens, UvRect};
    use crate::{Choice, Color, CornerRadii, Vec2};

    fn size(physical_width: u32, physical_height: u32, scale: f32) -> FrameSize {
        FrameSize {
            physical_width,
            physical_height,
            logical_width: physical_width as f32 / scale,
            logical_height: physical_height as f32 / scale,
        }
    }

    #[test]
    fn scissors_scale_and_clamp_to_the_frame() {
        let frame = size(200, 100, 2.0);

        assert_eq!(
            Scissor::inside(None, frame),
            Scissor {
                x: 0,
                y: 0,
                width: 200,
                height: 100
            }
        );

        assert_eq!(
            Scissor::inside(Some(Rect::new(10.0, 10.0, 20.0, 20.0)), frame),
            Scissor {
                x: 20,
                y: 20,
                width: 40,
                height: 40
            }
        );

        assert_eq!(
            Scissor::inside(Some(Rect::new(-10.0, 40.0, 500.0, 500.0)), frame),
            Scissor {
                x: 0,
                y: 80,
                width: 200,
                height: 20
            }
        );
    }

    #[test]
    fn samples_of_patterns_keep_their_size() {
        let backdrop = Backdrop {
            size: 2.0,
            ..Backdrop::default()
        };

        let pattern_size = |is_swatch| {
            let params = RoundedBoxParams {
                is_swatch,
                ..RoundedBoxParams::default()
            };

            EffectUniform::backdrop(size(200, 100, 1.0), backdrop, params).b[0]
        };

        assert_eq!(pattern_size(false), 2.0);
        assert_eq!(pattern_size(true), 1.0);
    }

    #[test]
    fn blur_levels_halve_and_never_reach_zero() {
        assert_eq!(blur_level_extent(1000, 0), 500);
        assert_eq!(blur_level_extent(1001, 0), 501);
        assert_eq!(blur_level_extent(1000, 3), 63);
        assert_eq!(blur_level_extent(1, 3), 1);
    }

    #[test]
    fn wider_blurs_read_deeper_levels() {
        let frame = size(1600, 1000, 1.0);

        let soft = blur_plan(frame, 4.0);
        let heavy = blur_plan(frame, 14.0);

        assert!(heavy.level > soft.level);
        assert!(heavy.level < BLUR_LEVEL_COUNT);
        assert!(soft.iterations <= 6 && heavy.iterations <= 6);
    }

    #[test]
    fn high_dpi_blurs_as_far_in_logical_pixels() {
        let normal = blur_plan(size(1000, 1000, 1.0), 9.0);
        let retina = blur_plan(size(2000, 2000, 2.0), 9.0);

        assert_eq!(retina.level, normal.level + 1);
    }

    #[test]
    fn every_pass_of_a_blur_goes_on_from_the_one_before() {
        let frame = size(1600, 1000, 1.0);
        let plan = blur_plan(frame, 14.0);
        let blur = Blur::behind(Rect::new(0.0, 0.0, 1600.0, 1000.0), plan, frame)
            .expect("the glass is in the frame");

        let passes: Vec<_> = blur.passes(frame).collect();

        assert_eq!(passes[0].source, BlurImage::Frame);
        for (before, after) in passes.iter().zip(&passes[1..]) {
            assert_eq!(before.target, after.source);
        }

        assert_eq!(passes.last().map(|pass| pass.target), Some(plan.result()));
    }

    #[test]
    fn weather_falls_in_front_of_what_covers_the_pattern() {
        let area = Rect::new(0.0, 0.0, 100.0, 100.0);
        let corners = CornerRadii::default();
        let color = Gradient::flat(Color::BLACK);

        let mut list = DrawList::default();
        assert_eq!(below_weather(list.commands()), None);

        list.add_backdrop(area, color, 1.0);
        list.finish();
        assert_eq!(below_weather(list.commands()), Some(0));

        list.add_plain_backdrop(area, corners, color, Vec2::ZERO, 1.0);
        list.finish();
        assert_eq!(below_weather(list.commands()), Some(1));

        // A preview of the background is a part of the page.
        list.add_backdrop_miniature(area, corners, Color::BLACK, 0.5, 1.0);
        list.finish();
        assert_eq!(below_weather(list.commands()), Some(1));
    }

    #[test]
    fn a_frame_draws_the_weather_behind_the_page_and_blurs_before_glass() {
        let frame = size(100, 100, 1.0);
        let area = Rect::new(0.0, 0.0, 100.0, 100.0);
        let color = Gradient::flat(Color::BLACK);

        let mut list = DrawList::default();
        list.add_backdrop(area, color, 1.0);
        list.add_blurred_backdrop(area, CornerRadii::default(), 9.0, 255);
        list.add_rounded_rect(area, CornerRadii::default(), Color::WHITE);
        list.finish();

        let [background, glass, page] = list.commands() else {
            panic!("expected the background, the glass and the page");
        };

        let blur = Blur::behind(area, blur_plan(frame, 9.0), frame).expect("glass in the frame");

        let backdrop = Backdrop::default();
        let draw = |command| Step::Draw(Draw::of(command, frame, backdrop).expect("in the frame"));

        assert_eq!(
            steps(&list, frame, backdrop).collect::<Vec<_>>(),
            [
                draw(background),
                Step::Weather,
                Step::Blur(blur),
                draw(glass),
                draw(page),
            ]
        );
    }

    /// Everything that a frame with these shapes draws.
    fn draws(frame: FrameSize, add_shapes: impl FnOnce(&mut DrawList)) -> Vec<Draw> {
        let mut list = DrawList::default();
        add_shapes(&mut list);
        list.finish();

        steps(&list, frame, Backdrop::default())
            .filter_map(|step| match step {
                Step::Draw(draw) => Some(draw),
                Step::Blur(_) | Step::Weather => None,
            })
            .collect()
    }

    #[test]
    fn a_draw_names_the_image_that_its_shader_reads() {
        let frame = size(100, 100, 1.0);
        let area = Rect::new(0.0, 0.0, 100.0, 100.0);
        let corners = CornerRadii::default();
        let photo = TextureId::from_raw(7);

        let draws = draws(frame, |list| {
            list.add_rounded_rect(area, corners, Color::WHITE);
            list.add_image(area, photo, Color::WHITE, corners, UvRect::FULL);
            list.add_blurred_backdrop(area, corners, 9.0, 255);
        });

        let pictures: Vec<_> = draws.iter().map(|draw| draw.picture).collect();
        let blurred = blur_plan(frame, 9.0).result();

        assert_eq!(
            pictures,
            [
                Picture::None,
                Picture::Texture(photo),
                Picture::Blurred(blurred)
            ]
        );
    }

    #[test]
    fn what_cannot_be_seen_is_not_drawn() {
        let frame = size(100, 100, 1.0);
        let area = Rect::new(0.0, 0.0, 100.0, 100.0);

        let draws = draws(frame, |list| {
            list.clipped(Rect::new(100.0, 0.0, 50.0, 50.0), |list| {
                list.add_rect(area, Color::WHITE);
            });

            list.clipped(Rect::new(10.0, 20.0, 30.0, 40.0), |list| {
                list.add_rect(area, Color::WHITE);
            });
        });

        let scissors: Vec<_> = draws.iter().map(|draw| draw.scissor).collect();

        assert_eq!(
            scissors,
            [Scissor {
                x: 10,
                y: 20,
                width: 30,
                height: 40
            }]
        );
    }

    /// The blurs that a frame with these pieces does. A piece with a spread is glass, and the
    /// others are plain shapes.
    fn blurs(pieces: &[(Rect, f32)], frame: FrameSize) -> Vec<Blur> {
        let corners = CornerRadii::default();
        let mut list = DrawList::default();

        for &(area, spread) in pieces {
            if spread > 0.0 {
                list.add_blurred_backdrop(area, corners, spread, 255);
            } else {
                list.add_rounded_rect(area, corners, Color::WHITE);
            }
        }

        list.finish();

        steps(&list, frame, Backdrop::default())
            .filter_map(|step| match step {
                Step::Blur(blur) => Some(blur),
                Step::Draw(_) | Step::Weather => None,
            })
            .collect()
    }

    #[test]
    fn glass_in_a_row_shares_a_blur() {
        let frame = size(800, 600, 1.0);
        let left = Rect::new(100.0, 100.0, 50.0, 50.0);
        let right = left.translate(Vec2::new(300.0, 0.0));

        let glass = |area| (area, 9.0);
        let softer_glass = |area| (area, 3.0);
        let shape = |area| (area, 0.0);

        let shared = blurs(&[glass(left), glass(right)], frame);
        let both = Blur::behind(left.union(right), blur_plan(frame, 9.0), frame);

        assert_eq!(shared, Vec::from_iter(both));
        assert_eq!(blurs(&[glass(left), softer_glass(right)], frame).len(), 2);
        assert_eq!(
            blurs(&[glass(left), shape(left), glass(right)], frame).len(),
            2
        );
    }

    /// Liquid glass that blurs by 3 pixels and bends the outer 10.
    const LENS: Lens = Lens {
        spread: 3.0,
        depth: 10.0,
        tone: 0.5,
    };

    #[test]
    fn liquid_glass_of_any_size_shares_a_blur() {
        let frame = size(800, 600, 1.0);
        let small = Rect::new(100.0, 100.0, 50.0, 50.0);
        let large = Rect::new(300.0, 100.0, 200.0, 150.0);

        let mut list = DrawList::default();
        list.add_liquid_glass(small, CornerRadii::default(), LENS, 255);
        list.add_liquid_glass(large, CornerRadii::default(), LENS, 255);
        list.finish();

        let steps: Vec<_> = steps(&list, frame, Backdrop::default()).collect();
        let blur = Blur::behind(small.union(large), blur_plan(frame, LENS.spread), frame)
            .expect("glass in the frame");

        assert_eq!(steps[0], Step::Blur(blur));
        assert!(matches!(steps[1..], [Step::Draw(_), Step::Draw(_)]));
    }

    #[test]
    fn the_shader_of_liquid_glass_gets_physical_pixels() {
        let area = Rect::new(100.0, 100.0, 200.0, 100.0);
        let corners = CornerRadii::new(1.0, 2.0, 3.0, 4.0);

        let draws = draws(size(1600, 1200, 2.0), |list| {
            list.add_liquid_glass(area, corners, LENS, 255);
        });

        let effect = draws[0].effect.expect("values for the shader");

        assert_eq!(effect.b, [400.0, 200.0, 20.0, LENS.tone]);
        assert_eq!(effect.c, [2.0, 4.0, 6.0, 8.0]);
        assert_eq!(effect.d[0], 2.0);
    }

    #[test]
    fn a_blur_leaves_out_what_no_glass_shows() {
        let frame = size(1600, 1000, 2.0);
        let button = Rect::new(300.0, 200.0, 60.0, 16.0);

        let blurs = blurs(&[(button, 4.0)], frame);
        let [blur] = blurs.as_slice() else {
            panic!("expected one blur");
        };

        for pass in blur.passes(frame) {
            let BlurImage::Level { level, .. } = pass.target else {
                panic!("a blur should leave the frame as it is");
            };

            let (width, height) = blur_level_size(frame, level);
            let Scissor { x, y, .. } = pass.scissor;

            assert!(pass.scissor.width < width / 3 && pass.scissor.height < height / 3);

            // The samples taken at the edges of the button have to be there too.
            let texel = 2.0 * (2_u32 << level) as f32;
            let margin = blur.plan.reach() / texel;
            assert!(x as f32 <= button.x * 4.0 / texel - margin);
            assert!(y as f32 <= button.y * 4.0 / texel - margin);
        }
    }

    #[test]
    fn glass_outside_of_the_frame_needs_no_blur() {
        let frame = size(800, 600, 1.0);
        let below = Rect::new(100.0, 900.0, 50.0, 50.0);

        assert_eq!(blurs(&[(below, 9.0)], frame), Vec::new());
    }

    #[test]
    fn every_shader_knows_every_pattern() {
        let shaders = [
            ("Direct3D", include_str!("direct3d/shaders.hlsl")),
            ("OpenGL", include_str!("opengl/shaders.frag")),
            ("WGSL", include_str!("shaders.wgsl")),
        ];

        let last = BackgroundStyle::ALL.len() - 1;
        let limit = format!(", 0, {last});");

        for (name, shader) in shaders {
            let has_limit = shader
                .lines()
                .any(|line| line.contains("style = clamp(") && line.ends_with(&limit));

            assert!(has_limit, "{name} should allow patterns up to {last}");

            for style in &BackgroundStyle::ALL[1..] {
                let number = style.shader_index();
                let is_drawn = shader.contains(&format!("case {number}: "));

                assert!(is_drawn, "{name} should draw {style:?}");
            }
        }
    }

    #[test]
    fn uniform_blocks_match_the_shader_layout() {
        assert_eq!(size_of::<ViewportUniform>(), 16);
        assert_eq!(size_of::<EffectUniform>(), 64);
    }
}
