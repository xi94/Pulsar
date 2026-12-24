//! Runs the tray menu and the login notice without a window.

use std::time::{Duration, Instant};

use pgui::{Context, ImageStore, InputEvent, Modifiers, RawInput, Waker};
use riot_client::{Step, StepState, Timeline};

use super::*;
use crate::accounts::games::GameSet;
use crate::accounts::library::Library;
use crate::art::Art;
use crate::command::FormPlace;
use crate::demo;
use crate::screens::login_card::{LoginState, LoginView};
use crate::settings::Settings;

const FRAME: Duration = Duration::from_millis(16);

/// A screen with sample accounts and a clock of its own.
struct Stage {
    ctx: Context,
    size: Vec2,
    now: Instant,
    library: Library,
    settings: Settings,
    art: Art,
    commands: Commands,
}

impl Stage {
    fn new(size: Vec2) -> Self {
        let mut library = Library::default();
        demo::add_accounts(&mut library, 0);

        Self {
            ctx: Context::new(),
            size,
            now: Instant::now(),
            library,
            settings: Settings::default(),
            art: ImageStore::new(Waker::noop(), |_| Err("there are no pictures".into())),
            commands: Commands::default(),
        }
    }

    /// Shows one frame, `after` the one before.
    fn frame<R>(
        &mut self,
        after: Duration,
        events: Vec<InputEvent>,
        show: impl FnOnce(&mut Ui<'_>, LibraryView<'_>, &mut Commands) -> R,
    ) -> R {
        self.now += after;

        let raw = RawInput {
            events,
            screen_size: self.size,
            time: self.now,
            ..RawInput::default()
        };

        let view = LibraryView {
            library: &self.library,
            settings: &self.settings,
            art: &self.art,
            game: Game::League,
            custom_banners: GameSet::default(),
            is_refreshing: false,
            now: 0,
        };

        let commands = &mut self.commands;
        let mut result = None;
        self.ctx
            .run(raw, |ui| result = Some(show(ui, view, commands)));

        result.expect("the frame was shown")
    }

    fn first_account(&self) -> AccountId {
        self.library.visible_in(Game::League)[0].id
    }
}

fn key(key: Key) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers: Modifiers::default(),
    }
}

// ---- The menu -------------------------------------------------------------------------------------

struct Menu {
    stage: Stage,
    state: TrayMenu,
    vault: VaultState,
}

impl Menu {
    fn new(vault: VaultState) -> Self {
        let mut menu = Self {
            stage: Stage::new(MENU_SIZE),
            state: TrayMenu::default(),
            vault,
        };

        menu.send(vec![]);
        menu.send(vec![]);
        menu
    }

    fn send(&mut self, events: Vec<InputEvent>) -> Option<TrayRequest> {
        let Self {
            stage,
            state,
            vault,
        } = self;

        stage.frame(FRAME, events, |ui, library, commands| {
            let view = TrayView {
                library,
                vault: *vault,
                update: UpdateState::None,
            };

            state.show(ui, &view, commands)
        })
    }
}

#[test]
fn the_keys_choose_an_account() {
    let mut menu = Menu::new(VaultState::Open);
    let account = menu.stage.first_account();

    menu.send(vec![key(Key::Down)]);
    let request = menu.send(vec![key(Key::Enter)]);

    assert!(matches!(request, Some(TrayRequest::Close)));
    assert_eq!(
        menu.stage.commands.take(),
        [Command::LogIn {
            account,
            game: Game::League
        }]
    );
}

#[test]
fn a_row_takes_the_pointer_wherever_it_is() {
    const NAME: Vec2 = Vec2::new(135.0, 112.0);
    const RANK: Vec2 = Vec2::new(135.0, 132.0);
    const REGION: Vec2 = Vec2::new(378.0, 120.0);
    const EMPTY: Vec2 = Vec2::new(300.0, 120.0);

    for position in [NAME, RANK, REGION, EMPTY] {
        let mut menu = Menu::new(VaultState::Open);
        let account = menu.stage.first_account();
        let modifiers = Modifiers::default();

        // Only a pointer that moves lights things up.
        for position in [NAME + EMPTY * 0.5, position] {
            menu.send(vec![InputEvent::PointerMove { position }]);
        }

        assert_eq!(menu.state.lit, Some(Spot::Account(account)), "{position:?}");

        menu.send(vec![InputEvent::PointerDown {
            position,
            modifiers,
        }]);

        let request = menu.send(vec![InputEvent::PointerUp { position }]);
        assert!(matches!(request, Some(TrayRequest::Close)), "{position:?}");
    }
}

#[test]
fn choosing_a_game_with_the_keys_goes_on_to_its_accounts() {
    let mut menu = Menu::new(VaultState::Open);
    let games = menu.stage.settings.ordered_games();

    menu.send(vec![key(Key::Left)]);
    menu.send(vec![key(Key::Down)]);
    let request = menu.send(vec![key(Key::Enter)]);

    assert!(request.is_none());
    assert_eq!(menu.state.game, Some(games[1]));
    assert!(matches!(menu.state.lit, Some(Spot::Account(_))));
}

#[test]
fn escape_leaves_the_form_before_the_menu() {
    let mut menu = Menu::new(VaultState::Open);

    menu.state.form = Some(TrayForm::add(Game::League, true));
    menu.send(vec![]);
    menu.send(vec![key(Key::Escape)]);

    assert!(menu.state.form.is_none());
}

#[test]
fn enter_saves_a_new_account_for_the_tray() {
    let mut menu = Menu::new(VaultState::Open);

    menu.state.form = Some(TrayForm::add(Game::League, true));
    menu.send(vec![]);
    menu.send(vec![InputEvent::Character('a')]);
    menu.send(vec![key(Key::Tab)]);
    menu.send(vec![InputEvent::Character('b')]);
    menu.send(vec![key(Key::Enter)]);

    let commands = menu.stage.commands.take();
    let [Command::SaveAccount(account, FormPlace::TrayMenu)] = commands.as_slice() else {
        panic!("expected one account, not {} commands", commands.len());
    };

    assert_eq!(account.details.username, "a");
    assert!(menu.state.form.is_none());
}

#[test]
fn locking_the_vault_throws_the_form_away() {
    let mut menu = Menu::new(VaultState::Open);

    menu.state.form = Some(TrayForm::add(Game::League, true));
    menu.vault = VaultState::Locked { is_checking: false };
    menu.send(vec![]);

    assert!(menu.state.form.is_none());
}

#[test]
fn the_locked_menu_hands_the_password_over_once() {
    let mut menu = Menu::new(VaultState::Locked { is_checking: false });

    menu.send(vec![InputEvent::Character('x')]);
    let request = menu.send(vec![key(Key::Enter)]);
    assert!(matches!(request, Some(TrayRequest::Unlock(password)) if *password == "x"));

    assert!(menu.send(vec![key(Key::Enter)]).is_none());
}

#[test]
fn there_is_nothing_to_lock_in_a_locked_vault() {
    let menu = Menu::new(VaultState::Open);
    let library = LibraryView {
        library: &menu.stage.library,
        settings: &menu.stage.settings,
        art: &menu.stage.art,
        game: Game::League,
        custom_banners: GameSet::default(),
        is_refreshing: false,
        now: 0,
    };

    let tools = |vault, update| {
        tools_for(&TrayView {
            library,
            vault,
            update,
        })
    };

    assert_eq!(
        tools(VaultState::Open, UpdateState::Available),
        [Tool::Update, Tool::OpenPulsar, Tool::Lock, Tool::Quit]
    );

    assert_eq!(
        tools(VaultState::Missing, UpdateState::None),
        [Tool::OpenPulsar, Tool::Quit]
    );
}

#[test]
fn closing_the_menu_keeps_only_the_chosen_game() {
    let mut menu = TrayMenu {
        game: Some(Game::Valorant),
        lit: Some(Spot::Tool(Tool::Quit)),
        form: Some(TrayForm::add(Game::Valorant, true)),
        ..TrayMenu::default()
    };

    menu.close();

    assert_eq!(menu.game, Some(Game::Valorant));
    assert_eq!(menu.lit, None);
    assert!(menu.form.is_none());
}

#[test]
fn the_arrow_keys_go_around() {
    let column = [Spot::Game(Game::League), Spot::Tool(Tool::Quit)];
    let [first, last] = column;

    assert_eq!(neighbour(&column, Some(first), 1), Some(last));
    assert_eq!(neighbour(&column, Some(last), 1), Some(first));
    assert_eq!(neighbour(&column, Some(first), -1), Some(last));
}

#[test]
fn the_arrow_keys_start_at_the_end_they_come_from() {
    let column = [Spot::Game(Game::League), Spot::Tool(Tool::Quit)];

    assert_eq!(neighbour(&column, None, 1), Some(column[0]));
    assert_eq!(neighbour(&column, None, -1), Some(column[1]));
    assert_eq!(neighbour(&[], None, 1), None);
    assert_eq!(neighbour(&[], None, -1), None);
}

// ---- The notice -----------------------------------------------------------------------------------

struct Corner {
    stage: Stage,
    notice: LoginNotice,
    login: LoginView,
}

impl Corner {
    /// A notice about a login that has just ended in `state`.
    fn new(state: LoginState) -> Self {
        let stage = Stage::new(NOTICE_SIZE);
        let account = stage.first_account();

        let mut timeline = Timeline::new(false);
        timeline.begin(Step::SignIn, stage.now);
        timeline.finish(StepState::Done, stage.now);

        let mut corner = Self {
            stage,
            notice: LoginNotice::default(),
            login: LoginView {
                account,
                game: Game::League,
                timeline,
                state,
            },
        };

        corner.wait(0.0, vec![]);
        corner
    }

    /// Lets time pass. Returns whether the notice is gone after it.
    fn wait(&mut self, seconds: f32, events: Vec<InputEvent>) -> bool {
        let Self {
            stage,
            notice,
            login,
        } = self;

        let after = Duration::from_secs_f32(seconds);
        stage.frame(after, events, |ui, view, commands| {
            notice.show(ui, &view, Some(login.clone()), commands)
        })
    }

    /// Whether the notice is gone once it had the time to fade out.
    fn fades_out(&mut self) -> bool {
        (0..60).any(|_| self.wait(FRAME.as_secs_f32(), vec![]))
    }
}

#[test]
fn the_notice_leaves_a_moment_after_a_login_that_worked() {
    let mut corner = Corner::new(LoginState::Succeeded);

    corner.wait(1.0, vec![]);
    assert!(!corner.fades_out());

    corner.wait(1.0, vec![]);
    assert!(corner.fades_out());
}

#[test]
fn the_notice_stays_while_the_pointer_is_on_it() {
    let mut corner = Corner::new(LoginState::Succeeded);

    // Without an icon to stand above, the panel starts at the top.
    let position = Vec2::new(NOTICE_SIZE.x * 0.5, 30.0);
    corner.wait(0.1, vec![InputEvent::PointerMove { position }]);
    corner.wait(0.1, vec![]);

    corner.wait(60.0, vec![]);
    assert!(!corner.fades_out());

    corner.wait(0.1, vec![InputEvent::PointerLeave]);
    corner.wait(0.1, vec![]);
    corner.wait(2.0, vec![]);
    assert!(corner.fades_out());
}

#[test]
fn another_try_brings_the_notice_back_to_the_start() {
    let mut corner = Corner::new(LoginState::Failed("It did not work.".to_owned()));

    corner.wait(4.0, vec![]);
    corner.login.state = LoginState::Running;
    corner.wait(10.0, vec![]);

    corner.login.state = LoginState::Failed("It did not work again.".to_owned());
    corner.wait(4.0, vec![]);
    assert!(!corner.fades_out());

    corner.wait(4.0, vec![]);
    assert!(corner.fades_out());
}

#[test]
fn the_notice_leaves_when_the_login_is_gone() {
    let mut corner = Corner::new(LoginState::Running);
    let Corner { stage, notice, .. } = &mut corner;

    let is_gone = (0..60).any(|_| {
        stage.frame(FRAME, vec![], |ui, view, commands| {
            notice.show(ui, &view, None, commands)
        })
    });

    assert!(is_gone);
}
