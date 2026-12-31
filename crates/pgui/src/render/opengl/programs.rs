//! The shader programs. The driver compiles them when the renderer starts.

use glow::HasContext;

use crate::error::GraphicsError;
use crate::graphics::draw_list::ShaderKind;
use crate::weather::WeatherKind;

/// The binding points of the uniform blocks.
pub(super) const VIEWPORT_BINDING: u32 = 0;
pub(super) const EFFECT_BINDING: u32 = 1;

const VERSION: &str = "#version 330 core\n";

const SHAPE: &str = include_str!("shape.vert");
const PARTICLE: &str = include_str!("particle.vert");
const FULLSCREEN: &str = include_str!("fullscreen.vert");
const FRAGMENT: &str = include_str!("shaders.frag");

/// The uniform blocks that share the effect's memory. A program has at most one of them.
const EFFECT_BLOCKS: [&str; 3] = ["ShadowConstants", "BackdropConstants", "BlurConstants"];

pub(super) struct Programs {
    solid: glow::Program,
    textured: glow::Program,
    color_picker: glow::Program,
    shadow: glow::Program,
    backdrop: glow::Program,
    backdrop_blur: glow::Program,
    liquid_glass: glow::Program,

    snow: glow::Program,
    rain: glow::Program,

    pub(super) halve: glow::Program,
    pub(super) blur: glow::Program,
}

impl Programs {
    pub(super) fn new(gl: &glow::Context) -> Result<Self, GraphicsError> {
        let compile = |vertex: &str, entry_point: &str| {
            link(gl, vertex, entry_point).map_err(|log| format!("{entry_point}: {log}"))
        };

        Ok(Self {
            solid: compile(SHAPE, "ps_solid")?,
            textured: compile(SHAPE, "ps_textured")?,
            color_picker: compile(SHAPE, "ps_color_picker")?,
            shadow: compile(SHAPE, "ps_shadow")?,
            backdrop: compile(SHAPE, "ps_backdrop")?,
            backdrop_blur: compile(SHAPE, "ps_backdrop_blur")?,
            liquid_glass: compile(SHAPE, "ps_liquid_glass")?,

            snow: compile(PARTICLE, "ps_snow")?,
            rain: compile(PARTICLE, "ps_rain")?,

            halve: compile(FULLSCREEN, "ps_downsample")?,
            blur: compile(FULLSCREEN, "ps_blur")?,
        })
    }

    pub(super) fn of(&self, kind: ShaderKind) -> glow::Program {
        match kind {
            ShaderKind::Solid => self.solid,
            ShaderKind::Textured => self.textured,
            ShaderKind::ColorPicker => self.color_picker,
            ShaderKind::Shadow => self.shadow,
            ShaderKind::Backdrop => self.backdrop,
            ShaderKind::BackdropBlur => self.backdrop_blur,
            ShaderKind::LiquidGlass => self.liquid_glass,
        }
    }

    pub(super) fn weather(&self, kind: WeatherKind) -> glow::Program {
        match kind {
            WeatherKind::Snow => self.snow,
            WeatherKind::Rain => self.rain,
        }
    }
}

/// Builds a program whose fragments come from `entry_point`. Fails with what the driver has to say.
fn link(
    gl: &glow::Context,
    vertex: &str,
    entry_point: &str,
) -> Result<glow::Program, GraphicsError> {
    let vertex = format!("{VERSION}{vertex}");
    let fragment = format!("{VERSION}#define PS_MAIN {entry_point}\n{FRAGMENT}");

    // SAFETY: The context is current. Shaders that are deleted stay for as long as a program has
    // them.
    unsafe {
        let program = gl.create_program()?;

        for (kind, source) in [
            (glow::VERTEX_SHADER, &vertex),
            (glow::FRAGMENT_SHADER, &fragment),
        ] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader).into());
            }

            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }

        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program).into());
        }

        bind_block(gl, program, "ViewportConstants", VIEWPORT_BINDING);
        for name in EFFECT_BLOCKS {
            bind_block(gl, program, name, EFFECT_BINDING);
        }

        Ok(program)
    }
}

/// Has the block `name` read its values from `binding`, if the program uses it at all.
fn bind_block(gl: &glow::Context, program: glow::Program, name: &str, binding: u32) {
    // SAFETY: The context is current and the program belongs to it.
    unsafe {
        if let Some(block) = gl.get_uniform_block_index(program, name) {
            gl.uniform_block_binding(program, block, binding);
        }
    }
}
