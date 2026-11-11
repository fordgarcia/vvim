// SPDX-License-Identifier: GPL-3.0-or-later
//! VVIM's model, kept free of GTK so it can be unit-tested without a display: the tile
//! layouts and how a file runs.

pub mod columns;
pub mod grid;
pub mod java;
pub mod launch;
pub mod layout;
pub mod python;
pub mod run;
pub mod tiles;
