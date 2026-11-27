//! Small building blocks. Each returns a styled element the view decorates with
//! its own click handler, so listeners keep access to the view's state.

mod button;
mod checkbox;
mod chip;
mod empty;
mod kbd;
mod menu;
pub use menu::{menu_item, menu_separator};
mod switch;
mod tab;
pub mod text_field;

pub use button::{icon_button, primary_button, secondary_button};
pub use checkbox::checkbox;
pub use chip::{chip, dot};
pub use empty::empty_state;
pub use kbd::kbd;
pub use switch::switch;
pub use tab::tab;
