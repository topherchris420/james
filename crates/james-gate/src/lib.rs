//! The host's side of reviewed input: what James can understand and judge by
//! itself, before and alongside any model.
//!
//! - [`instant`] reads a few plain requests ("press enter", `type "hello"`,
//!   "click at 640, 400") into one [`Action`](james_platform::Action) with no
//!   model, network or screenshot reading. The result is a proposal like any
//!   other: it still goes to the review card and waits for Allow once.
//! - [`risk`] is James's own, deterministic look at one action and the window
//!   it is aimed at: plain-language cautions for the review card, and the one
//!   kind of model proposal James refuses outright (typing a destructive shell
//!   command).
//!
//! Nothing here authorizes anything. A caution can only add care; a model or
//! an app's window title can make James warn more, never less. See ADR 011 in
//! `docs/ARCHITECTURE.md`.

pub mod instant;
pub mod risk;
mod shell;
