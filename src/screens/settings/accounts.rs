//! The section about ranks, new accounts and how Pulsar signs in.

use pgui::prelude::*;

use super::{Options, TOOL_HEIGHT};
use crate::command::Command;
use crate::screens::library;
use crate::settings::{RankBorder, RankEmblem};

impl Options<'_, '_> {
    pub(super) fn show_accounts(&mut self, page: &mut OptionsUi<'_>) {
        self.show_ranks(page);
        self.show_new_accounts(page);
        self.show_login(page);
    }

    fn show_ranks(&mut self, page: &mut OptionsUi<'_>) {
        page.group("Ranks");
        let ranks = OptionRow::new("Ranks and icons")
            .description("Looks up each Riot ID on OP.GG for its icon, level and rank.")
            .keywords("opgg op.gg profile icon level rank tier lp lookup online stats");

        page.toggle(
            ranks,
            &mut self.settings.look_up_ranks,
            self.defaults.look_up_ranks,
        );

        self.show_rank_looks(page);
    }

    fn show_new_accounts(&mut self, page: &mut OptionsUi<'_>) {
        page.group("Adding accounts");
        let riot_id = OptionRow::new("Ask for a Riot ID")
            .description("New accounts start with the Riot ID and region fields.")
            .keywords("riot id name tag region new add account form");

        page.toggle(
            riot_id,
            &mut self.settings.ask_for_riot_id,
            self.defaults.ask_for_riot_id,
        );
    }

    fn show_rank_looks(&mut self, page: &mut OptionsUi<'_>) {
        let view = &self.view.library;
        let (settings, defaults) = (&mut *self.settings, &self.defaults);
        let tile_size = Vec2::new(150.0, 118.0);

        let emblem = OptionRow::new("Rank emblem")
            .description("The art beside each rank.")
            .keywords("emblem helmet classic crest icon tier badge art style")
            .shown(settings.look_up_ranks);

        page.gallery(
            emblem,
            &mut settings.rank_emblem,
            defaults.rank_emblem,
            |picked| {
                let tile = |emblem: RankEmblem, size| {
                    let note = match emblem {
                        RankEmblem::Classic => "Full emblems",
                        RankEmblem::Helmet => "Helmet crests",
                    };

                    SelectableTile::new(emblem.label(), size, move |ui| {
                        library::show_emblem_sample(ui, view, emblem);
                    })
                    .note(note)
                };

                Gallery::new(picked, RankEmblem::ALL, tile).tile_size(tile_size)
            },
        );

        let border = OptionRow::new("Rank border")
            .description("Frames each profile icon with its rank.")
            .keywords("wings frame border avatar profile icon tier decoration")
            .shown(settings.look_up_ranks);

        let account = self.samples.ranked(view.accounts);
        page.gallery(
            border,
            &mut settings.rank_border,
            defaults.rank_border,
            |picked| {
                let tile = move |border: RankBorder, size| {
                    let note = match border {
                        RankBorder::Wings => "Tier wings",
                        RankBorder::Off => "Plain icon",
                    };

                    SelectableTile::new(border.label(), size, move |ui| {
                        library::show_border_sample(ui, view, border, account);
                    })
                    .note(note)
                };

                Gallery::new(picked, RankBorder::ALL, tile).tile_size(tile_size)
            },
        );

        let levels = OptionRow::new("Show levels")
            .description("The account level on profile icons and unranked accounts.")
            .keywords("level number badge profile icon hide avatar")
            .shown(settings.look_up_ranks);

        page.toggle(levels, &mut settings.show_levels, defaults.show_levels);

        let decay = OptionRow::new("Decay warnings")
            .description("Estimates when Diamond and higher start losing LP.")
            .keywords("decay inactive inactivity days lose lp points master challenger rank")
            .shown(settings.look_up_ranks);

        page.toggle(
            decay,
            &mut settings.warn_about_decay,
            defaults.warn_about_decay,
        );
    }

    fn show_login(&mut self, page: &mut OptionsUi<'_>) {
        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        page.group("Logging in");
        let launch = OptionRow::new("Launch game after login")
            .description("Presses Play once you're signed in.")
            .keywords("auto play autoplay start game launch automatically play button");

        page.toggle(launch, &mut settings.launch_game, defaults.launch_game);

        let hide = OptionRow::new("Hide Riot Client during login")
            .description("Signs in out of sight. Shows the client if it needs you.")
            .keywords("invisible background stealth focus steal hidden window minimized quiet");

        page.toggle(
            hide,
            &mut settings.hide_riot_client,
            defaults.hide_riot_client,
        );

        let live_view = OptionRow::new("Live view of hidden client")
            .description("Mirrors the hidden Riot Client in a corner while logging in.")
            .keywords("debug preview mirror watch see hidden riot client login window")
            .detail()
            .shown(settings.hide_riot_client);

        page.toggle(live_view, &mut settings.live_view, defaults.live_view);

        page.group("Riot Client");
        self.show_client_location(page);
    }

    fn show_client_location(&mut self, page: &mut OptionsUi<'_>) {
        const GAP: f32 = 10.0;

        let row = OptionRow::new("Location")
            .description("Found automatically when you log in.")
            .keywords(
                "riot client path folder install exe riotclientservices browse locate find \
                 launcher",
            )
            .block(TOOL_HEIGHT);

        let commands = &mut *self.commands;

        page.setting(
            row,
            &mut self.settings.riot_client_path,
            &self.defaults.riot_client_path,
            |space, path| {
                space.block(|ui| {
                    ui.with_layout(Layout::right_to_left().with_spacing(GAP), |ui| {
                        let browse = Button::tool(Icon::Folder, "Browse").height(TOOL_HEIGHT);
                        if ui.add(browse).clicked() {
                            commands.push(Command::LocateRiotClient);
                        }

                        let shown = if path.is_empty() {
                            "Not found yet"
                        } else {
                            path.as_str()
                        };

                        let label = Label::new(shown).style(TextStyle::Secondary).faint();
                        ui.add(label.cut_start().width(ui.available_width()));
                    });
                });
            },
        );
    }
}
