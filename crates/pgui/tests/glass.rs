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

/// The opacity of what a text field in a form is filled with, on glass of `kind`.
fn field_opacity(kind: GlassKind) -> u32 {
    /// Glyphs and lines are not what the field is filled with.
    const LARGE: f32 = 20.0;

    let mut ctx = Context::new();
    ctx.style_mut().glass.kind = kind;

    let input = RawInput {
        screen_size: SCREEN,
        ..RawInput::default()
    };

    ctx.run(input, |ui| {
        ui.text_edit(&mut String::new());
    });

    let list = ctx.draw_list();
    let solid = list
        .commands()
        .iter()
        .filter(|command| command.shader == ShaderKind::Solid);

    solid
        .flat_map(|command| {
            let first = command.index_offset as usize;
            &list.indices()[first..first + command.index_count as usize]
        })
        .collect::<Vec<_>>()
        .chunks(3)
        .filter_map(|triangle| {
            let corners = [0, 1, 2].map(|corner| list.vertices()[*triangle[corner] as usize]);
            let heights = corners.map(|corner| corner.position[1]);
            let height = heights.into_iter().fold(f32::MIN, f32::max)
                - heights.into_iter().fold(f32::MAX, f32::min);

            (height > LARGE).then_some(corners[0].color >> 24)
        })
        .max()
        .unwrap_or_default()
}

/// The blur of a piece of glass, and the strength of the colour on it from 0 (clear) to 255 (solid).
#[derive(Debug)]
struct Pane {
    blur: f32,
    cover: u32,
}

/// The window behind an open dialog, and the dialog itself.
fn panes_of_a_dialog(kind: GlassKind) -> (Pane, Pane) {
    const FRAMES: u32 = 20;

    let sheet_shader = match kind {
        GlassKind::Liquid => ShaderKind::LiquidGlass,
        GlassKind::Frosted | GlassKind::Off => ShaderKind::BackdropBlur,
    };

    let mut ctx = Context::new();
    ctx.style_mut().glass.kind = kind;

    let start = Instant::now();
    for frame in 0..FRAMES {
        let input = RawInput {
            screen_size: SCREEN,
            time: start + Duration::from_millis(100) * frame,
            ..RawInput::default()
        };

        ctx.run(input, |ui| {
            Modal::new().show(ui, true, |ui| ui.label("In front"));
        });
    }

    let list = ctx.draw_list();
    let commands = list.commands();

    // The colour comes right after the glass that it covers.
    let pane_at = |glass: usize| {
        let first = commands[glass + 1].index_offset as usize;

        Pane {
            blur: commands[glass].rounded_box.edge_width,
            cover: list.vertices()[list.indices()[first] as usize].color >> 24,
        }
    };

    let behind = commands
        .iter()
        .position(|command| command.shader == ShaderKind::BackdropBlur)
        .expect("a dialog blurs the window");

    let sheet = commands
        .iter()
        .rposition(|command| command.shader == sheet_shader)
        .expect("a dialog is made of glass");

    (pane_at(behind), pane_at(sheet))
}

#[test]
fn the_window_shows_through_a_dialog() {
    const FAINT: u32 = 64;
    const CLEAR: u32 = 215;

    for kind in [GlassKind::Frosted, GlassKind::Liquid] {
        let (behind, sheet) = panes_of_a_dialog(kind);

        // The glass has nothing to show if the window is already gone behind it.
        assert!(behind.blur < sheet.blur, "{kind:?}");
        assert!(behind.cover < FAINT, "{kind:?}");
        assert!(sheet.cover < CLEAR, "{kind:?}");
    }
}

#[test]
fn nobody_can_read_what_is_behind_a_dialog() {
    /// Letters are about this high, and a blur as wide as that leaves only their colour.
    const LETTER: f32 = 11.0;
    const READABLE: u32 = 165;

    for kind in [GlassKind::Frosted, GlassKind::Liquid] {
        let (_, sheet) = panes_of_a_dialog(kind);

        assert!(sheet.blur >= LETTER, "{kind:?}: {sheet:?}");
        assert!(sheet.cover >= READABLE, "{kind:?}: {sheet:?}");
    }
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
fn glass_has_no_shadow_inside() {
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

    assert_eq!(shadows_inside(GlassKind::Off), 1);
    assert_eq!(shadows_inside(GlassKind::Frosted), 0);
    assert_eq!(shadows_inside(GlassKind::Liquid), 0);
}

/// Shows what `add` adds in the corner of the window, with the pointer on it for a while.
fn hover_over(kind: GlassKind, add: impl Fn(&mut Ui<'_>)) -> Context {
    const INSIDE: Vec2 = Vec2::new(20.0, 16.0);

    let mut ctx = Context::new();
    ctx.style_mut().glass.kind = kind;

    let mut time = Instant::now();
    let mut frame = |events| {
        time += Duration::from_millis(100);
        let input = RawInput {
            screen_size: SCREEN,
            events,
            time,
            ..RawInput::default()
        };

        ctx.run(input, &add);
    };

    frame(vec![]);
    frame(vec![InputEvent::PointerMove { position: INSIDE }]);
    for _ in 0..10 {
        frame(vec![]);
    }

    ctx
}

#[test]
fn a_toolbar_control_stays_glass_under_the_pointer() {
    let dropdown = |ui: &mut Ui<'_>| {
        ui.dropdown(&mut 1, [(1, "One"), (2, "Two")]);
    };

    let button = |ui: &mut Ui<'_>| {
        ui.add(Button::new("Clear").kind(ButtonKind::Quiet));
    };

    for kind in [GlassKind::Frosted, GlassKind::Liquid] {
        let shown = [
            ("dropdown", hover_over(kind, dropdown)),
            ("button", hover_over(kind, button)),
        ];

        for (name, ctx) in shown {
            let cover = cover_of_last_glass(&ctx);
            assert!(
                cover.is_some_and(|cover| (1..200).contains(&cover)),
                "{kind:?} {name}: {cover:?}"
            );
        }
    }
}

#[test]
fn a_text_field_lets_the_glass_show_through() {
    assert_eq!(field_opacity(GlassKind::Off), 255);

    let liquid = field_opacity(GlassKind::Liquid);
    assert!(liquid > 0 && liquid < 160, "{liquid}");
}
