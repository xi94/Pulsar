//! The built-in icon set.
//!
//! Icons are small alpha masks embedded in the library. Like letters, they are redrawn at the size
//! they are shown at. Widgets draw them tinted with a theme colour, so they follow the theme. A few
//! simple glyphs that must stay crisp at any size (chevrons, the search lens, window buttons) are
//! drawn as vectors by the [`Painter`](crate::Painter) instead.

macro_rules! icons {
    ($($variant:ident => $file:literal,)*) => {
        /// A built-in icon.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Icon {
            $($variant,)*
        }

        impl Icon {
            /// Every icon, in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];

            /// How many icons there are.
            pub const COUNT: usize = Self::ALL.len();

            /// The icon's PNG file.
            pub fn png(self) -> &'static [u8] {
                match self {
                    $(Self::$variant => include_bytes!(concat!("../../assets/icons/", $file, ".png")),)*
                }
            }

            /// The icon's file name, without extension.
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $file,)*
                }
            }
        }
    };
}

icons! {
    Account => "account",
    Add => "add",
    ArrowBack => "arrow_back",
    Check => "check",
    Close => "close",
    Copy => "copy",
    Download => "download",
    Edit => "edit",
    EditBox => "edit_box",
    Eye => "eye",
    EyeOff => "eye_off",
    File => "file",
    Folder => "folder",
    FolderOpen => "folder_open",
    Grid => "grid",
    Image => "image",
    Key => "key",
    List => "list",
    Lock => "lock",
    Menu => "menu",
    Minimize => "minimize",
    Open => "open",
    Play => "play",
    Power => "power",
    Reset => "reset",
    Rows => "rows",
    Settings => "settings",
    Sync => "sync",
    Trash => "trash",
    Update => "update",
}

impl Icon {
    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_a_png() {
        for &icon in Icon::ALL {
            assert!(
                icon.png().starts_with(b"\x89PNG"),
                "{} is not a PNG",
                icon.name()
            );

            assert_eq!(Icon::ALL[icon.index()], icon);
        }
    }
}
