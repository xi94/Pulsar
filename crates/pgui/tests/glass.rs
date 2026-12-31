//! Checks what the kinds of glass do to surfaces, written against the public API.

use std::time::{Duration, Instant};

use pgui::prelude::*;
use pgui::{RawInput, ShaderKind};

const SCREEN: Vec2 = Vec2::new(400.0, 300.0);

/// The shaders that draw a card and a toolbar button on glass of `kind`, in order.
fn shaders_of(kind: GlassKind) -> Vec<ShaderKind> {
    let mut ctx = Context::new();
    ctx.style_mut().glass.kind = kind;

    let input = RawInput {
        screen_size: SCREEN,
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

/// Shows `list` with two tiles, and drags the first one until it is all the way up.
fn drag_a_tile(kind: GlassKind, list: impl Fn() -> TileList<'static, u8>) -> Context {
    const START: Vec2 = Vec2::new(50.0, 30.0);
    const END: Vec2 = Vec2::new(70.0, 60.0);

    let mut ctx = Context::new();
    ctx.style_mut().glass.kind = kind;

    let mut time = Instant::now();
    let mut is_dragging = false;
    let mut frame = |events| {
        time += Duration::from_millis(100);
        let input = RawInput {
            screen_size: SCREEN,
            events,
            time,
            ..RawInput::default()
        };

        ctx.run(input, |ui| {
            let tiles = list().reorderable(true).show(ui, &[1, 2], |_, _| {});
            is_dragging = tiles.is_dragging;
        });
    };

    frame(vec![]);
    frame(vec![InputEvent::PointerMove { position: START }]);
    frame(vec![InputEvent::PointerDown {
        position: START,
        modifiers: Modifiers::default(),
    }]);

    frame(vec![InputEvent::PointerMove { position: END }]);
    for _ in 0..10 {
        frame(vec![]);
    }

    assert!(is_dragging);
    ctx
}

/// The strongest colour on the middle of the last glass, from 0 (clear) to 255 (solid). Nothing if
/// there is no glass.
fn cover_of_last_glass(ctx: &Context) -> Option<u32> {
    let list = ctx.draw_list();
    let commands = list.commands();

    let is_glass = |shader| matches!(shader, ShaderKind::BackdropBlur | ShaderKind::LiquidGlass);
    let glass = commands
        .iter()
        .rposition(|command| is_glass(command.shader))?;

    let vertices_of = |place: usize| {
        let command = &commands[place];
        let first = command.index_offset as usize;
        let indices = &list.indices()[first..first + command.index_count as usize];
        indices.iter().map(|&index| list.vertices()[index as usize])
    };

    // A filled shape starts in its middle, and an outline has nothing there.
    let middle = vertices_of(glass).next()?.position;

    (glass + 1..commands.len())
        .flat_map(vertices_of)
        .filter(|vertex| vertex.position == middle)
        .map(|vertex| vertex.color >> 24)
        .max()
}

#[test]
fn what_is_dragged_stays_glass() {
    for kind in [GlassKind::Frosted, GlassKind::Liquid] {
        let card = drag_a_tile(kind, || TileList::cards(150.0, 100.0));
        let row = drag_a_tile(kind, || TileList::rows(50.0));

        for (name, ctx) in [("card", card), ("row", row)] {
            let cover = cover_of_last_glass(&ctx);
            assert!(
                cover.is_some_and(|cover| (80..230).contains(&cover)),
                "{kind:?} {name}: {cover:?}"
            );
        }
    }

    let solid = drag_a_tile(GlassKind::Off, || TileList::cards(150.0, 100.0));
    assert_eq!(cover_of_last_glass(&solid), None);
}

#[test]
fn liquid_glass_has_no_shadow_inside() {
    let area = Rect::new(100.0, 100.0, 120.0, 60.0);

    let shadows_inside = |kind| {
        let mut ctx = Context::new();
        ctx.style_mut().glass.kind = kind;

        let input = RawInput {
            screen_size: SCREEN,
            ..RawInput::default()
        };

        ctx.run(input, |ui| ui.painter().popup_shadow(area, 4.0, 1.0));

        let commands = ctx.draw_list().commands().iter();
        let shadows: Vec<_> = commands
            .filter(|command| command.shader == ShaderKind::Shadow)
            .collect();

        assert_ne!(shadows.len(), 0);

        shadows
            .iter()
            .filter(|shadow| shadow.clip.is_none_or(|clip| clip.contains(area.center())))
            .count()
    };

    assert_eq!(shadows_inside(GlassKind::Frosted), 1);
    assert_eq!(shadows_inside(GlassKind::Liquid), 0);
}
