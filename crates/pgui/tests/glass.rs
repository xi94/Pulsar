//! Checks what the kinds of glass do to surfaces, written against the public API.

use pgui::prelude::*;
use pgui::{RawInput, ShaderKind};

/// The shaders that draw a card and a toolbar button on glass of `kind`, in order.
fn shaders_of(kind: GlassKind) -> Vec<ShaderKind> {
    let mut ctx = Context::new();
    ctx.style_mut().glass.kind = kind;

    let input = RawInput {
        screen_size: Vec2::new(400.0, 300.0),
        ..RawInput::default()
    };

    ctx.run(input, |ui| {
        Frame::card()
            .size(Vec2::new(200.0, 100.0))
            .show(ui, |ui| ui.available_size());

        ui.dropdown(&mut 1, [(1, "One"), (2, "Two")]);
    });

    let commands = ctx.draw_list().commands().iter();
    commands.map(|command| command.shader).collect()
}

fn count(shaders: &[ShaderKind], kind: ShaderKind) -> usize {
    shaders.iter().filter(|&&shader| shader == kind).count()
}

#[test]
fn every_kind_of_glass_has_its_own_shader() {
    let off = shaders_of(GlassKind::Off);
    assert_eq!(count(&off, ShaderKind::BackdropBlur), 0);
    assert_eq!(count(&off, ShaderKind::LiquidGlass), 0);

    let frosted = shaders_of(GlassKind::Frosted);
    assert_eq!(count(&frosted, ShaderKind::BackdropBlur), 2);
    assert_eq!(count(&frosted, ShaderKind::LiquidGlass), 0);

    let liquid = shaders_of(GlassKind::Liquid);
    assert_eq!(count(&liquid, ShaderKind::BackdropBlur), 0);
    assert_eq!(count(&liquid, ShaderKind::LiquidGlass), 2);
}
