//! Reusable UI building blocks. They only know about the theme, never about scans or files;
//! pages in `crate::pages` put them together.

pub mod animation;
pub mod badge;
pub mod button;
pub mod card;
pub mod dialog;
pub mod empty_state;
pub mod page_header;
pub mod progress;
pub mod side_nav;

pub use button::Button;
pub use card::{StatValue, card, stat_row};
