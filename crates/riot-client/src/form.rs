//! Making sense of the client's page from the kinds and labels of what is on it.
//!
//! macOS only offers the page as a tree of elements, with no way to search in it. The tree is read
//! once into a list of [`Node`]s, in the order that they are on the page, and everything is found
//! in that list.

use crate::watch::ClientView;

const USERNAME_FIELD: &str = "USERNAME";
const PASSWORD_FIELD: &str = "PASSWORD";
const PLAY_BUTTON: &str = "Play";
const SIGN_IN_BUTTON: &str = "Sign in";
const LOGIN_ERROR: &str = "Login error";

/// What Riot writes on the page itself when a sign-in is refused.
const KNOWN_ERRORS: [&str; 2] = [
    "Your login credentials don't match an account in our system.",
    "Sorry, we're having trouble signing you in right now. Please try again later.",
];

/// What sort of element something on the page is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Kind {
    Button,
    TextField,

    /// A text field that hides what is typed into it.
    SecretField,
    Tooltip,

    #[default]
    Other,
}

/// One element of the page. Texts that it doesn't have are empty.
#[derive(Clone, Default)]
pub(crate) struct Node {
    pub(crate) kind: Kind,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) value: String,
    pub(crate) placeholder: String,
}

impl Node {
    /// Whether the element is called `name`, in capital letters or not.
    fn is_named(&self, name: &str) -> bool {
        [&self.title, &self.description, &self.placeholder]
            .into_iter()
            .any(|label| label.eq_ignore_ascii_case(name))
    }

    fn shows(&self, text: &str) -> bool {
        [&self.value, &self.title, &self.description]
            .into_iter()
            .any(|shown| shown == text)
    }
}

/// Where the two fields of the sign-in form are in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fields {
    pub(crate) username: usize,
    pub(crate) password: usize,

    /// Whether they have the names that they have in English.
    are_named: bool,
}

/// Finds the sign-in form.
pub(crate) fn find_fields(page: &[Node]) -> Option<Fields> {
    let named = |kind, name| {
        page.iter()
            .position(|node| node.kind == kind && node.is_named(name))
    };

    if let Some(username) = named(Kind::TextField, USERNAME_FIELD)
        && let Some(password) = named(Kind::SecretField, PASSWORD_FIELD)
    {
        return Some(Fields {
            username,
            password,
            are_named: true,
        });
    }

    // The names differ in other languages, but there is always one field that hides its text.
    let first = |kind| page.iter().position(|node| node.kind == kind);
    Some(Fields {
        username: first(Kind::TextField)?,
        password: first(Kind::SecretField)?,
        are_named: false,
    })
}

pub(crate) fn find_sign_in_button(page: &[Node]) -> Option<usize> {
    find_button(page, SIGN_IN_BUTTON)
}

pub(crate) fn find_play_button(page: &[Node]) -> Option<usize> {
    find_button(page, PLAY_BUTTON)
}

fn find_button(page: &[Node], name: &str) -> Option<usize> {
    page.iter()
        .position(|node| node.kind == Kind::Button && node.is_named(name))
}

/// What the page shows. `is_enabled` is asked about the Play button, by its place in the list.
pub(crate) fn view_of(page: &[Node], is_enabled: impl FnOnce(usize) -> bool) -> ClientView {
    if let Some(fields) = find_fields(page) {
        return ClientView {
            window_shown: true,
            login_form_shown: true,
            login_error: login_error(page, fields),
            ..ClientView::default()
        };
    }

    let play = find_play_button(page);
    ClientView {
        window_shown: true,
        play_shown: play.is_some(),
        play_enabled: play.is_some_and(is_enabled),
        ..ClientView::default()
    }
}

/// What the form says went wrong, which is empty when its words can't be read.
fn login_error(page: &[Node], fields: Fields) -> Option<String> {
    let tooltip = page.iter().find(|node| node.kind == Kind::Tooltip);

    // In other languages the error has another name, but it is the only tooltip on the form.
    let has_error =
        page.iter().any(|node| node.shows(LOGIN_ERROR)) || (!fields.are_named && tooltip.is_some());

    if !has_error {
        return None;
    }

    let known = KNOWN_ERRORS
        .into_iter()
        .find(|error| page.iter().any(|node| node.shows(error)));

    let in_tooltip = || {
        let tooltip = tooltip?;
        [&tooltip.description, &tooltip.title, &tooltip.value]
            .into_iter()
            .map(String::as_str)
            .find(|text| !text.is_empty() && *text != LOGIN_ERROR)
    };

    Some(known.or_else(in_tooltip).unwrap_or_default().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(kind: Kind, title: &str) -> Node {
        Node {
            kind,
            title: title.to_owned(),
            ..Node::default()
        }
    }

    fn form() -> Vec<Node> {
        vec![
            node(Kind::Other, "Riot Client"),
            node(Kind::TextField, "Username"),
            node(Kind::SecretField, "Password"),
            node(Kind::Button, "Sign in"),
        ]
    }

    /// The form of a client that isn't in English.
    fn translated_form() -> Vec<Node> {
        vec![
            node(Kind::TextField, "ANVÄNDARNAMN"),
            node(Kind::SecretField, "LÖSENORD"),
        ]
    }

    fn view(page: &[Node]) -> ClientView {
        view_of(page, |_| true)
    }

    #[test]
    fn the_form_is_found_by_the_names_of_its_fields() {
        let mut page = form();
        page.insert(0, node(Kind::TextField, "Search"));

        let fields = find_fields(&page).expect("a form");
        assert_eq!((fields.username, fields.password), (2, 3));
        assert_eq!(find_sign_in_button(&page), Some(4));
    }

    #[test]
    fn a_placeholder_is_a_name_too() {
        let page = [
            node(Kind::TextField, "Search"),
            Node {
                kind: Kind::TextField,
                placeholder: "USERNAME".to_owned(),
                ..Node::default()
            },
            node(Kind::SecretField, "PASSWORD"),
        ];

        assert_eq!(find_fields(&page).expect("a form").username, 1);
    }

    #[test]
    fn a_form_in_another_language_is_found_by_its_password_field() {
        let fields = find_fields(&translated_form()).expect("a form");
        assert_eq!((fields.username, fields.password), (0, 1));

        assert_eq!(find_fields(&[node(Kind::TextField, "Search")]), None);
    }

    #[test]
    fn a_form_without_an_error_has_none() {
        assert_eq!(view(&form()).login_error, None);
        assert_eq!(view(&translated_form()).login_error, None);

        // A tooltip on the English form is only an error when it says so.
        let mut page = form();
        page.push(node(Kind::Tooltip, "Show password"));
        assert_eq!(view(&page).login_error, None);
    }

    #[test]
    fn an_error_is_read_from_the_page_first_and_then_from_its_tooltip() {
        let locked = "Your account has been locked.";
        let mut page = form();
        page.push(node(Kind::Other, "Login error"));
        assert_eq!(view(&page).login_error.as_deref(), Some(""));

        page.push(Node {
            description: "Login error".to_owned(),
            ..node(Kind::Tooltip, locked)
        });

        assert_eq!(view(&page).login_error.as_deref(), Some(locked));

        page.push(Node {
            value: KNOWN_ERRORS[0].to_owned(),
            ..Node::default()
        });

        assert_eq!(view(&page).login_error.as_deref(), Some(KNOWN_ERRORS[0]));
    }

    #[test]
    fn a_tooltip_is_the_error_of_a_form_in_another_language() {
        let mut page = translated_form();
        page.push(node(Kind::Tooltip, "Fel lösenord"));

        assert_eq!(view(&page).login_error.as_deref(), Some("Fel lösenord"));
    }

    #[test]
    fn play_counts_once_the_form_is_gone() {
        let page = [
            node(Kind::Button, "Home"),
            node(Kind::Other, "Play"),
            node(Kind::Button, "Play"),
        ];

        let view = view_of(&page, |place| place == 2);
        assert!(view.window_shown && view.play_shown && view.play_enabled);
        assert!(!view.login_form_shown);

        assert!(!view_of(&page, |_| false).play_enabled);
        assert!(!view_of(&form(), |_| true).play_shown);
    }
}
