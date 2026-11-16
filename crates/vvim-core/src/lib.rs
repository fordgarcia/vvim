// SPDX-License-Identifier: GPL-3.0-or-later
//! VVIM's model, kept free of GTK so it can be unit-tested without a display: the tile
//! layouts, how a file runs, and the audio visualizer's analysis.

pub mod columns;
pub mod grid;
pub mod java;
pub mod launch;
pub mod layout;
pub mod neovim;
pub mod python;
pub mod run;
pub mod tiles;
pub mod visualizer;
